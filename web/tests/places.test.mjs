// A modal asks; a place is a widget (da-6du3o, da-jozgv).
//
// vividn, 2026-09-29: «always open the new tab directly next to the current
// one, so that the user can quickly return to the previously open tab
// (which would then close this temporary tab.) There will be a nice
// animation sliding to the right too … That makes it obvious that the user
// can then swipe back». So `openPlace(kind)` brings forward the root tab
// already holding the kind, or opens a TRANSIENT one and slides onto it.
// Since da_1519fev6 (vividn) it opens last, just left of More, stays there
// italic when left, one at a time, and a tap on it in front keeps it. Sync is its first user: the commands widget's one `Sync`
// button, and `/sync/approve#…`.
//
// That is a PHONE's (da-jozgv). vividn, 2026-09-29: «I think this is good on
// mobile, but the experience on desktop is not great … I would still have
// it be a modal on desktop». So on a desktop the same `openPlace` draws the
// widget in a modal (layout/PlaceModal.svelte), whose `Open as tab` hands
// it to the tab a phone gets.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, along, atRest, keepRoot, rootTab, settingsDoor, swipeOver, widgetPane } from './support/layout.mjs';
import { until } from './support/until.mjs';
import { reach } from './support/commands.mjs';
import { unfold } from './support/bar.mjs';

before(startApp);
after(stopApp);

// The root tabs by the layout each holds: a destination's word is not its name (da_ny50xf4t).
const rootTabs = (page) => page.locator('.root-bar [role="tab"]').evaluateAll((all) => all.map((b) => b.dataset.layout));

const shown = (page) => page.locator('.root-bar [role="tab"][aria-selected="true"]').evaluate((b) => b.dataset.layout);

const italic = (page) =>
	page
		.locator('.root-bar [role="tab"]')
		.evaluateAll((all) =>
			all.filter((b) => getComputedStyle(b).fontStyle === 'italic').map((b) => b.dataset.layout)
		);

/** This device's open layouts, as the shell wrote them. */
const openList = (page) => page.evaluate(() => JSON.parse(localStorage.getItem('datum.layout.root.v1') ?? 'null'));

const rootContent = (page) => page.locator('section.root > .content');

/** The modal a place opens on a desktop. */
const modal = (page, kind = 'sync') => page.locator(`dialog.sheet[open][data-place="${kind}"]`);

/**
 * The history entry the browser is on, as #lib/back.ts numbers them: 0 for one it did not push. Kit keeps its
 * state inside the entry, serialized by devalue: an array whose first item maps each key to its value's index.
 */
const depth = (page) =>
	page.evaluate(() => {
		const held = history.state?.['sveltekit:metadata']?.state;
		const values = held ? JSON.parse(held) : [];
		return values[0]?.back === undefined ? 0 : values[values[0].back];
	});

/** Open the place `kind` and wait for it to have slid in: a tap during the slide is a tap on the tab it left. */
async function openPlace(page, kind) {
	await page.evaluate((kind) => window.datum.shell.openPlace(kind), kind);
	await until(() => shown(page), (t) => t === kind);
	await atRest(rootContent(page));
}

/** Every transform the root's tab in front takes from now on, while it is `moving`, and whether it faded. */
const watch = (page) =>
	rootContent(page).evaluate((el) => {
		window.__strip = { moved: [], faded: false };
		new MutationObserver(() => {
			if (el.classList.contains('moving'))
				window.__strip.moved.push(el.querySelector(':scope > .tab-body:not(.behind)')?.style.transform ?? '');
			if (el.classList.contains('fading')) window.__strip.faded = true;
		}).observe(el, { attributes: true, attributeFilter: ['style', 'class'], subtree: true });
	});
const strip = (page) => page.evaluate(() => window.__strip);

/** The open list `names`, the first in front. */
const opened = (...names) => ({
	prepare: (context) =>
		context.addInitScript(
			(json) => localStorage.setItem('datum.layout.root.v1', json),
			JSON.stringify({ names, active: 0 })
		)
});

// The CLI over a commands pane, whose `Sync` is the door these open by: the
// shipped tree had one until da-mwp4m took it off collect.
const WITH_COMMANDS = JSON.stringify(along('column', widgetPane('repl', 'cli'), widgetPane('cmd', 'command')));
const desktop = sharedApp({ ...DESKTOP, desk: null });
const onDesktop = (fn) => desktop.solo(fn, WITH_COMMANDS);
const phone = sharedApp(PHONE);

describe('a place on a desktop', () => {
	test('the Sync button opens it in a modal, not a tab, and the browser’s back closes it', async () => {
		await onDesktop(async ({ page, errors }) => {
			const was = await depth(page);
			const sync = page.locator('.bar.commands [data-command="sync"]');
			assert.equal((await sync.innerText()).trim(), 'sync');
			assert.equal(await sync.getAttribute('data-act'), 'open');
			await sync.click();
			await modal(page).locator('.sync header').waitFor();
			assert.equal((await modal(page).locator('.sheet-head > span').innerText()).trim(), 'sync');
			// Found as a pane is, by its title, and named once: the head says it, not the widget too.
			const pane = modal(page).locator('section.pane[data-title="sync"]');
			assert.equal(await pane.count(), 1);
			assert.equal(await pane.locator('h2').isVisible(), false);
			assert.deepEqual(await rootTabs(page), ['main']);
			await until(() => depth(page), (at) => at === was + 1);
			await page.goBack();
			await modal(page).waitFor({ state: 'detached' });
			assert.deepEqual(await rootTabs(page), ['main']);
			assert.deepEqual(errors, []);
		});
	});

	for (const [how, close] of [
		['Escape', (page) => page.keyboard.press('Escape')],
		['the backdrop', (page) => page.mouse.click(4, 4)],
		['×', (page) => modal(page).locator('.sheet-head .close').click()]
	]) {
		test(`${how} closes it, and takes its history entry with it`, async () => {
			await onDesktop(async ({ page }) => {
				const was = await depth(page);
				await page.evaluate(() => window.datum.shell.openPlace('sync'));
				await modal(page).locator('.sync header').waitFor();
				await until(() => depth(page), (at) => at === was + 1);
				await close(page);
				await modal(page).waitFor({ state: 'detached' });
				await until(() => depth(page), (at) => at === was);
				assert.deepEqual(await rootTabs(page), ['main']);
			});
		});
	}

	test('Open as tab puts it in the bar’s next place, kept (da_i6mpb36b), which the back leaves', async () => {
		await withApp(
			async ({ page }) => {
				await page.evaluate(() => window.datum.shell.openPlace('sync'));
				const asTab = modal(page).locator('.as-tab');
				assert.equal(await asTab.getAttribute('data-act'), 'open');
				await asTab.click();
				await modal(page).waitFor({ state: 'detached' });
				await until(() => shown(page), (t) => t === 'sync');
				await atRest(rootContent(page));
				assert.deepEqual(await rootTabs(page), ['main', 'tail', 'sync']);
				assert.deepEqual(await italic(page), [], 'the place is kept');
				await page.locator('.host[data-widget="sync"] .sync header').waitFor();
				// The modal's entry was handed on, not a second one pushed: one back is the way home.
				await page.goBack();
				await until(() => shown(page), (t) => t === 'main');
				assert.deepEqual(await rootTabs(page), ['main', 'tail', 'sync']);
				assert.equal(await depth(page), 0);
			},
			{ ...DESKTOP, ...opened('main', 'tail') }
		);
	});

	// vremya on #356: a place is a NAME, which the tab resolves through its
	// layout; the modal has to draw what that name resolves to, not a kind of
	// the same spelling. `dayview` is `only('dayview', 'daystrip', …)`.
	test('a place whose name is not its kind opens the widget its layout holds', async () => {
		await onDesktop(async ({ page }) => {
			const was = await depth(page);
			await page.evaluate(() => window.datum.shell.openPlace('dayview'));
			const dayview = modal(page, 'dayview');
			await dayview.locator('.strip .today-line').waitFor();
			assert.equal((await dayview.locator('.sheet-head > span').innerText()).trim(), 'dayview');
			await dayview.locator('.sheet-head .close').click();
			await dayview.waitFor({ state: 'detached' });
			await until(() => depth(page), (at) => at === was);
		});
	});

	// canary-deepseek-v4-pro on #356: the tab migrates what it resolves
	// (`inline` → `migrated`), and so must the modal. A save of `dayview`
	// carrying the retired `dayHeight: 85` (da-r0ydu) draws a day that
	// follows its box in the tab; in the modal it has to as well.
	test('a place’s save is migrated in the modal as it is in the tab', async () => {
		await onDesktop(async ({ page }) => {
			const settings = { dayHeight: 85, freezeToday: true };
			await page.evaluate(
				(settings) =>
					window.datum.layouts.saveLayout({
						version: 1,
						name: 'dayview',
						root: {
							id: 'dv',
							active: 0,
							bar: { edge: 'top', align: 'start' },
							tabs: [{ id: 'dv-tab', content: { id: 'dv-w', kind: 'daystrip', settings } }]
						}
					}),
				settings
			);
			await page.evaluate(() => window.datum.shell.openPlace('dayview'));
			const grip = modal(page, 'dayview').locator('.today-line');
			await grip.waitFor();
			await until(() => grip.getAttribute('aria-valuenow').then(Number), (n) => n !== 85);
		});
	});

	test('a root tab holding it is brought forward, and no modal opens', async () => {
		await onDesktop(async (app) => {
			const { page } = app;
			await page.evaluate(() => window.datum.shell.openPlace('sync', true));
			await until(() => shown(page), (t) => t === 'sync');
			await keepRoot(page);
			await rootTab(page, 'main').click();
			await until(() => shown(page), (t) => t === 'main');
			await page.locator('.bar.commands [data-command="sync"]').click();
			await until(() => shown(page), (t) => t === 'sync');
			assert.equal(await modal(page).count(), 0);
			assert.deepEqual(await rootTabs(page), ['main', 'sync']);
		});
	});

	test('in a pane, it is just the widget', async () => {
		await onDesktop(async ({ page }) => {
			const tab = await page.evaluate(() => {
				const [first] = window.datum.layout.current().root.tabs[0].content.children;
				return first.tabs[0].id;
			});
			await page.evaluate((tab) => window.datum.shell.widgetInto(tab, 'sync'), tab);
			await page.locator('section.pane[data-title="sync"] .sync header').waitFor();
			// A root tab holding the kind is what `openPlace` looks for, not a pane.
			await page.evaluate(() => window.datum.shell.openPlace('sync'));
			await modal(page).locator('.sync header').waitFor();
			assert.deepEqual(await rootTabs(page), ['main']);
		});
	});

	test('/sync/approve#… opens the Sync place', async () => {
		await onDesktop(async (app) => {
			await app.goto('/sync/approve#eyJ9');
			await modal(app.page).locator('.sync header').waitFor();
		});
	});
});

describe('a place on a phone', () => {
	test('it opens beside the tab you were on, sliding in; a second open focuses it', async () => {
		await phone.solo(async ({ page, errors }) => {
			await watch(page);
			await openPlace(page, 'sync');
			assert.deepEqual(await rootTabs(page), ['main', 'sync']);
			assert.deepEqual(await italic(page), [], 'the place is kept (da_i6mpb36b)');
			assert.ok(
				(await strip(page)).moved.some((t) => /translateX\(-\d/.test(t)),
				`the view did not slide right onto it: ${JSON.stringify(await strip(page))}`
			);
			await page.locator('.host[data-widget="sync"] .sync header').waitFor();
			assert.equal(await modal(page).count(), 0);
			// Kept: a reload knows it.
			await until(() => openList(page), (l) => l.names.join() === 'main,sync');

			const id = await page.evaluate(() => window.datum.layout.current().root.tabs[1].id);
			await openPlace(page, 'sync');
			assert.deepEqual(await rootTabs(page), ['main', 'sync']);
			assert.equal(await page.evaluate(() => window.datum.layout.current().root.tabs[1].id), id);
			assert.deepEqual(errors, []);
		});
	});
	test('opens as the bar’s temporary tab, from whichever tab you are on (da_t8tn2xum); a tap back slides back and leaves it there', async () => {
		await withApp(
			async ({ page, errors }) => {
				await openPlace(page, 'sync');
				assert.deepEqual(await rootTabs(page), ['main', 'tail', 'cli', 'sync']);
				await watch(page);
				await rootTab(page, 'main').click();
				await until(() => shown(page), (t) => t === 'main');
				assert.deepEqual(await rootTabs(page), ['main', 'tail', 'cli', 'sync']);
				assert.deepEqual(await italic(page), []);
				assert.ok(
					(await strip(page)).moved.some((t) => /translateX\(\d/.test(t)),
					`the view did not slide back: ${JSON.stringify(await strip(page))}`
				);

				// Another takes its place: there is one temporary tab (da_t8tn2xum).
				await rootTab(page, 'tail').click();
				await openPlace(page, 'aliases');
				assert.deepEqual(await rootTabs(page), ['main', 'tail', 'cli', 'aliases']);
				await rootTab(page, 'cli').click();
				await until(() => shown(page), (t) => t === 'cli');
				assert.deepEqual(await rootTabs(page), ['main', 'tail', 'cli', 'aliases']);
				assert.deepEqual(errors, []);
			},
			{ ...PHONE, ...opened('main', 'tail', 'cli') }
		);
	});

	// canary-kimi-k3 on #349 (13440, 13491): a tab asked for while a slide is
	// landing waits for it and is found by its id.
	test('a tap during the slide back lands on the tab tapped', async () => {
		await withApp(
			async ({ page }) => {
				await openPlace(page, 'sync');
				assert.deepEqual(await rootTabs(page), ['main', 'tail', 'cli', 'sync']);
				await page.evaluate(async () => {
					const { shell } = window.datum;
					shell.activate(0);
					// Two frames in: the 150 ms slide back is under way.
					for (let i = 0; i < 2; i++) await new Promise((r) => requestAnimationFrame(r));
					shell.activate(2);
				});
				await until(() => shown(page), (t) => t === 'cli');
				await atRest(rootContent(page));
				assert.deepEqual(await rootTabs(page), ['main', 'tail', 'cli', 'sync']);
				assert.equal(await shown(page), 'cli');
			},
			{ ...PHONE, ...opened('main', 'tail', 'cli') }
		);
	});

	test('the browser’s back returns to the tab it was opened from, and leaves it there', async () => {
		await phone.solo(async ({ page }) => {
			await openPlace(page, 'sync');
			await page.goBack();
			await until(() => shown(page), (t) => t === 'main');
			assert.deepEqual(await rootTabs(page), ['main', 'sync']);
		});
	});

	// da-hoqfg: the tab in front is the one opened from until the slide lands,
	// so a back pressed meanwhile found no place in front and was dropped.
	test('a back pressed while it slides in still returns', async () => {
		await phone.solo(async ({ page }) => {
			const during = await page.evaluate(async () => {
				const { shell, layout } = window.datum;
				await shell.openPlace('sync');
				// Two frames in: the slide in is under way.
				for (let i = 0; i < 2; i++) await new Promise((r) => requestAnimationFrame(r));
				const { tabs, active } = layout.current().root;
				history.back();
				return tabs[active].layout;
			});
			assert.notEqual(during, 'sync', 'the back was pressed after the slide landed');
			await until(() => shown(page), (t) => t === 'main');
			await atRest(rootContent(page));
			assert.deepEqual(await rootTabs(page), ['main', 'sync']);
		});
	});

	// da_b8q7f0ix: that tab was in front already, so asking for it did nothing, and the slide landed on the place.
	for (const [how, go, lands = 'main'] of [
		['a tap on the tab it slides in from', () => document.querySelector('.root-bar [role="tab"][data-layout="main"]').click()],
		['leaving it', () => window.datum.shell.leavePlace()],
		['opening the layout it slides in from', () => void window.datum.shell.open('main')],
		[
			'a tap on the tab it slides in from, then on another,',
			async () => {
				document.querySelector('.root-bar [role="tab"][data-layout="main"]').click();
				await new Promise(requestAnimationFrame);
				document.querySelector('.root-bar [role="tab"][data-layout="tail"]').click();
			},
			'tail'
		]
	])
		test(`${how} while it slides in ends on ${lands}, a step back from the place`, async () => {
			await withApp(
				async ({ page, errors }) => {
					await page.evaluate(async () => {
						await window.datum.shell.openPlace('sync');
						// Two frames in: the slide in is under way.
						for (let i = 0; i < 2; i++) await new Promise(requestAnimationFrame);
						if (window.datum.shell.inPlace()) throw new Error('the slide landed first');
					});
					await page.evaluate(go);
					// The place's own entry is 1, and the tab gone to since is a step of its own.
					await until(() => depth(page), (d) => d === 2);
					await atRest(rootContent(page));
					assert.equal(await shown(page), lands);
					assert.equal(await page.locator('[role="menu"]').count(), 0, 'the tap opened the menu of the tab');
					await page.goBack();
					await until(() => shown(page), (t) => t === 'sync');
					assert.deepEqual(errors, []);
				},
				{ ...PHONE, ...opened('main', 'tail') }
			);
		});

	// canary-kimi-k3 on #349: one `pushed` flag for every place made leaving
	// the first pop the second's history entry, and the pop slide the second
	// closed too.
	test('a place opened from a place takes its place, and the back returns to the first, the temporary tab again (da_t8tn2xum)', async () => {
		await phone.solo(async ({ page }) => {
			await openPlace(page, 'sync');
			await openPlace(page, 'aliases');
			await until(() => rootTabs(page), (t) => t.join() === 'main,aliases');
			await atRest(rootContent(page));
			assert.equal(await shown(page), 'aliases');
			await page.goBack();
			await until(() => shown(page), (t) => t === 'sync');
			assert.deepEqual(await rootTabs(page), ['main', 'sync']);
		});
	});

	test('a reload keeps it while it is in front, and closes it once it is left (da_t8tn2xum)', async () => {
		await phone.solo(async (app) => {
			const { page } = app;
			await openPlace(page, 'sync');
			assert.deepEqual(await italic(page), []);
			await until(() => openList(page), (l) => l?.names.join() === 'main,sync' && l.active === 1);
			await app.reload();
			await until(() => shown(page), (t) => t === 'sync');
			assert.deepEqual(await rootTabs(page), ['main', 'sync']);
			await openPlace(page, 'sync');
			assert.deepEqual(await rootTabs(page), ['main', 'sync'], 'opening it again made a second');
			await rootTab(page, 'main').click();
			// Left only once the slide lands: a reload before that finds it still in front (da_qlyrggg3).
			await until(() => openList(page), (l) => l?.names.join() === 'main');
			await app.reload();
			assert.deepEqual(await rootTabs(page), ['main']);
		});
	});

	test('in a pane, it is just the widget', async () => {
		await phone.solo(async ({ page }) => {
			const tab = await page.evaluate(() => {
				const [first] = window.datum.layout.current().root.tabs[0].content.children;
				return first.tabs[0].id;
			});
			await page.evaluate((tab) => window.datum.shell.widgetInto(tab, 'sync'), tab);
			await page.locator('section.pane[data-title="sync"] .sync header').waitFor();
			// A root tab holding the kind is what `openPlace` looks for, not a pane.
			await openPlace(page, 'sync');
			assert.deepEqual(await rootTabs(page), ['main', 'sync']);
		});
	});

	test('/sync/approve#… opens the Sync place', async () => {
		await phone.solo(async (app) => {
			await app.goto('/sync/approve#eyJ9');
			await until(() => shown(app.page), (t) => t === 'sync');
			assert.deepEqual(await rootTabs(app.page), ['main', 'sync']);
		});
	});

	// da-ria1a: the place unmounts the tab it left, and with it the commands
	// widget; what its bar was showing is kept, and so is its clearing. The
	// root keeps one layout here: a layout once opened stays mounted
	// (da-tajsm), and these are about the bar that comes back anew.
	const commands = (page) => page.locator('.bar.commands');
	/** `opened`, with one layout kept mounted at the root. */
	const alone = (...names) => ({
		prepare: async (context) => {
			await context.addInitScript(() => (window.__datumKeptLayouts = 1));
			await opened(...names).prepare(context);
		}
	});
	const back = (page) => commands(page).locator('button[data-back]');
	/** To the place and back to `command`, by a tap on its tab, the bar remounted. */
	async function roundTrip(page) {
		const bar = await commands(page).elementHandle();
		await openPlace(page, 'sync');
		await rootTab(page, 'command').click();
		await until(() => shown(page), (t) => t === 'command');
		await commands(page).waitFor();
		assert.equal(await bar.evaluate((el) => el.isConnected), false, 'the place did not unmount the bar');
	}

	test('the commands widget is still inside `db` when you come back; Back there is kept too', async () => {
		await withApp(
			async ({ page, errors }) => {
				await commands(page).locator('button[data-command="db"]').click();
				await back(page).waitFor();
				await roundTrip(page);
				assert.equal(await back(page).count(), 1, 'the bar came back at the top');
				assert.equal(await commands(page).locator('button[data-command="db migrate"]').count(), 1);

				await back(page).click();
				await back(page).waitFor({ state: 'detached' });
				await roundTrip(page);
				assert.equal(await back(page).count(), 0, 'Back was undone by the round trip');
				assert.equal(await commands(page).locator('button[data-command="db"]').count(), 1);
				assert.deepEqual(errors, []);
			},
			{ ...PHONE, reducedMotion: 'reduce', ...alone('command') }
		);
	});

	// canary-kimi-k3 on #357: kept as a session setting is, so it goes with
	// the tab — a built-in layout reopened mints the same ids, and must not
	// come back drilled.
	test('closing the tab and reopening its layout starts the bar at the top', async () => {
		await withApp(
			async ({ page, errors }) => {
				await commands(page).locator('button[data-command="db"]').click();
				await back(page).waitFor();
				const id = await page.evaluate(() => window.datum.layout.current().root.tabs[0].id);
				await page.evaluate(() => window.datum.shell.close(0));
				await until(() => rootTabs(page), (t) => t.join() === 'tail');
				await page.evaluate(() => window.datum.shell.open('command'));
				await until(() => shown(page), (t) => t === 'command');
				await commands(page).waitFor();
				assert.equal(await page.evaluate(() => window.datum.layout.current().root.tabs.find((t) => t.layout === 'command').id), id, 'a new id: this proves nothing');
				assert.equal(await back(page).count(), 0, 'the reopened tab came back drilled');
				assert.deepEqual(errors, []);
			},
			{ ...PHONE, reducedMotion: 'reduce', ...opened('command', 'tail') }
		);
	});

	test('a held command comes back with its flags, and the line with the ones tapped', async () => {
		await withApp(
			async ({ page, errors }) => {
				const box = await (await reach(commands(page), 'moment')).boundingBox();
				await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
				await page.mouse.down();
				await commands(page).locator('button[data-flag]').first().waitFor();
				await page.mouse.up();
				await commands(page).locator('button[data-flag="moment -q"]').click();
				await page.waitForFunction(() => document.querySelector('.prompt-bar input').value === 'moment -q ');
				await roundTrip(page);
				assert.equal(await commands(page).locator('button[data-flag="moment -t"]').count(), 1, 'the flags are gone');
				assert.equal(await page.locator('.prompt-bar input').inputValue(), 'moment -q ');

				// Escape peels the flags to the submenu they were held in, which is kept too.
				await page.keyboard.press('Escape');
				await commands(page).locator('button[data-flag]').first().waitFor({ state: 'detached' });
				await roundTrip(page);
				assert.equal(await commands(page).locator('button[data-flag]').count(), 0, 'Escape was undone by the round trip');
				assert.equal(await commands(page).locator('button[data-command="moment"]').count(), 1, 'the submenu was not kept');
				assert.deepEqual(errors, []);
			},
			{ ...PHONE, reducedMotion: 'reduce', ...alone('command') }
		);
	});

	test('a swipe back returns to the tab left of it, and leaves it there', async () => {
		await withApp(
			async ({ page }) => {
				await openPlace(page, 'sync');
				await atRest(rootContent(page));
				assert.deepEqual(await rootTabs(page), ['main', 'tail', 'sync']);
				await swipeOver(page, rootContent(page), 150, 0);
				await until(() => shown(page), (t) => t === 'tail');
				assert.deepEqual(await rootTabs(page), ['main', 'tail', 'sync']);
			},
			{ ...PHONE, ...opened('main', 'tail') }
		);
	});

	// vremya on #349: with no slide to wait out, the closer runs at once, so
	// the history entry has to be the new place's before the tab switches.
	test('under reduced motion, a place opened from a place takes its place too', async () => {
		await withApp(
			async ({ page }) => {
				await openPlace(page, 'sync');
				await openPlace(page, 'aliases');
				await until(() => rootTabs(page), (t) => t.join() === 'main,aliases');
				await page.goBack();
				await until(() => shown(page), (t) => t === 'sync');
				assert.deepEqual(await rootTabs(page), ['main', 'sync']);
			},
			{ ...PHONE, reducedMotion: 'reduce' }
		);
	});

	test('under reduced motion it fades, and nothing slides', async () => {
		await withApp(
			async ({ page }) => {
				await watch(page);
				await openPlace(page, 'sync');
				assert.equal(await shown(page), 'sync');
				await rootTab(page, 'main').click();
				await until(() => shown(page), (t) => t === 'main');
				const { moved, faded } = await strip(page);
				assert.deepEqual(moved, [], 'a transform moved the strip');
				assert.ok(faded, 'it did not fade');
			},
			{ ...PHONE, reducedMotion: 'reduce' }
		);
	});
});

// vividn, 2026-10-15: «also add a sync menu in the gear» (da-s9r58), whose items are settings's now. A typed
// `sync` opened the Sync place too, until vividn, 2026-11-05: «It should
// instead do `sync run`» (da-5lpeg): it syncs, as `datum sync` does.
describe('the ways into Sync, on a fresh phone', () => {
	const fresh = { ...PHONE, home: null };
	// Home hides the input bar (da_3lfcvrct), so what is typed is typed on Collect.
	const typing = { ...PHONE, home: ON_COLLECT };

	test('a typed bare `sync` in no chain says so, and how to start one, and opens nothing (da-5lpeg)', async () => {
		await withApp(async ({ page, errors }) => {
			// Typed, not `submit`: a fresh phone's page has no CLI widget to echo it in.
			const input = page.locator('.prompt-bar input');
			await input.fill('sync');
			await input.press('Enter');
			await unfold(page);
			await until(
				() => page.locator('.prompt-bar .section.output').innerText(),
				(t) => /in no sync chain/.test(t) && /sync chain invite/.test(t)
			);
			assert.notEqual(await shown(page), 'sync');
			assert.equal(await page.locator('.host[data-widget="sync"]').count(), 0);
			assert.deepEqual(errors, []);
		}, typing);
	});

	// da-6kddf: `backups` typed alone, beside `sync`.
	test('a typed bare `backups` opens the Backups place, and says so', async () => {
		await withApp(async ({ page, errors }) => {
			const input = page.locator('.prompt-bar input');
			await input.fill('backups');
			await input.press('Enter');
			await until(() => shown(page), (t) => t === 'backups');
			await page.locator('.host[data-widget="backups"] [data-backup="save"]').waitFor();
			await unfold(page);
			await until(
				() => page.locator('.prompt-bar .section.output').innerText(),
				(t) => /backups are in the backups widget/.test(t)
			);
			assert.deepEqual(errors, []);
		}, typing);
	});

	// The gear's items are the settings widget's since da_ny50xf4t.
	test('settings lists Sync, which opens it', async () => {
		await withApp(async ({ page, errors }) => {
			await settingsDoor(page, 'Sync');
			await until(() => shown(page), (t) => t === 'sync');
			await page.locator('.host[data-widget="sync"] .sync header').waitFor();
			assert.deepEqual(errors, []);
		}, fresh);
	});
});
