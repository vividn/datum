// A first visit opens welcome · setup · collect (da-u7vz8; the second tab was `track` until da-rgyq8).
//
// vividn, 2026-10-08: «let's actually start on first open with a different
// set of tabs. So maybe a welcome widget as first tab that explains what
// datum is, some basic ideas to be aware of, and a basic user flow. The
// second tab can be the track/spec widget directly … Then comes the
// "collect" tab, which is like "main" today», and «All tabs are closeable,
// and welcome would be no different. Maybe the welcome widget could explain
// how to close tabs».
//
// So: a device that has never been here opens the three, `welcome` in
// front; `setup` is the next tab; it closes the way it says it does,
// leaving the others, and More brings it back; and a device that has
// been here keeps the tabs it had. What the WORDS claim about the page is
// done to the page here, by the controls they name.
//
// Its own «Close welcome» button went (da-6tk9t, vividn, 2026-11-09: «let's
// remove the "close welcome" button on the welcome tab»): it closes as any tab.
//
// And it is short (da-uzyih.19). vividn, 2026-10-22: «trim down the welcome
// page considerably after the tutorial is in … it should mostly just welcome
// you, give a tag line, tell you to point your agent there, maybe link to the
// repo? and give docs». What it taught is the tutorial's Introduction
// (tutorial.test.mjs reads it there).

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, manage, more, rootMenuButton, pane, rootTab, settled, titledPane, titles } from './support/layout.mjs';
import { until } from './support/until.mjs';
import { BAR, fold, unfold } from './support/bar.mjs';
import { relayed, startRelay, statusUnread, withWallClock } from './support/sync.mjs';

before(startApp);
after(stopApp);

const FIRST = ['welcome', 'fieldlist', 'collect', 'analyze', 'sync'];
/** What those tabs read: each a destination's word (da_ny50xf4t). */
const SHOWN = ['Home', 'Fields', 'Collect', 'Analyze', 'Sync'];
const FRESH_DESKTOP = { ...DESKTOP, home: null, desk: null };
const FRESH_PHONE = { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true }, home: null };

/** The names the root bar's tabs hold, in order. */
const rootNames = (page) =>
	page.evaluate(() => window.datum.shell.rootTabs(window.datum.layout.current()).map((t) => t.layout));

/** The widget kind the root tab in front shows, if it shows one: in a pane of its own (da-7nh4l). */
const front = (page) =>
	page.evaluate(() => {
		const { tabs, active } = window.datum.layout.current().root;
		const { content } = tabs[active];
		const [only] = content.children?.length === 1 ? content.children[0].tabs : [];
		return [tabs[active].layout, content.kind ?? only?.content.kind];
	});


describe('a first visit', () => {
	for (const [what, device, collect] of [
		['a desktop', FRESH_DESKTOP, ['dayview', 'tail', 'collect', 'nowview', 'stats']],
		['a phone', FRESH_PHONE, ['tail', 'nowview', 'collect']]
	])
		test(`${what} opens welcome · fields · collect on welcome; fields opens the presets in its own place; collect is the page it opened before`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				assert.deepEqual(await rootNames(page), FIRST);
				assert.deepEqual(await page.locator('.root-bar [role="tab"]').allInnerTexts(), SHOWN);
				assert.deepEqual(await front(page), ['welcome', 'welcome']);
				// Nothing about it is an edit: no dot, and no offer of a new
				// default to a device that starts on it.
				assert.equal(await page.locator('.root-bar [role="tab"].modified').count(), 0);
				assert.equal(await page.locator('dialog.confirm').count(), 0);

				await rootTab(page, 'fieldlist').click();
				await until(() => front(page), ([name]) => name === 'fieldlist');
				// Its «+ new field» opens the presets and manual setup in the list's place (da_zv4oi7r4), and its ‹ goes back.
				await page.locator('.host[data-widget="fieldlist"] button.track').click();
				await page.locator('.host[data-widget="fieldlist"] form.manual').waitFor();
				assert.equal(await page.locator('dialog.sheet[data-place]').count(), 0, 'no place opened');
				await page.locator('.host[data-widget="fieldlist"] [data-back-from-setup]').click();
				await page.locator('.host[data-widget="fieldlist"] button.track').waitFor();
				assert.deepEqual(await front(page), ['fieldlist', 'fieldlist']);

				await rootTab(page, 'collect').click();
				await until(() => front(page), ([name]) => name === 'collect');
				await app.idle();
				assert.deepEqual(await titles(page), collect);
				assert.deepEqual(app.errors, []);
			}, device);
		});

	// ONE STATE FOR EVERY TAB (da-qu9j8), open on a first visit. vividn, 2026-11-11: «we should keep the output section
	// consistently open or closed (open by default) even on setup and welcome. That will prevent awkward resizes as
	// you switch tabs». It reversed setup's (da-339ec) and welcome's (da-djys5), which each shut it on arriving.
	// Home has no input bar at all since da_ny50xf4t, so neither is drawn there, and leaving it finds the fold as it was.
	for (const [what, device] of [
		['a desktop', FRESH_DESKTOP],
		['a phone', FRESH_PHONE]
	])
		test(`on ${what}, the output section starts closed, Home draws no bar (da_3lfcvrct), and switching tabs never opens or closes it`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				const output = page.locator(`${BAR} .section.output`);
				await page.locator('.host.welcome').waitFor();
				await page.locator(`${BAR} input`).waitFor({ state: 'attached' });
				assert.equal(await output.count(), 0, 'the output section started open (da_u6ng35af)');
				assert.equal(await page.locator(BAR).isVisible(), false, 'Home draws the input bar');
				const tour = async (open) => {
					for (const name of ['analyze', 'collect', 'welcome', 'analyze', 'collect']) {
						await page.evaluate((n) => window.datum.shell.open(n), name);
						await until(() => front(page), ([n]) => n === name);
						await app.idle();
						// It slides down out of sight first (da_fnhwvum4), and then is gone.
						if (name === 'welcome') await page.locator(BAR).waitFor({ state: 'hidden' });
						else assert.equal(await output.count(), open ? 1 : 0, `on ${name} the output section is ${open ? 'closed' : 'open'}`);
					}
				};
				await tour(false);
				await unfold(page);
				await tour(true);
				await fold(page);
				await tour(false);
				assert.deepEqual(app.errors, []);
			}, device);
		});

	// Empty, it says what it is (da-qu9j8). vividn, 2026-11-11: «when the output section is empty maybe we shuold put
	// some help text (not too auffällig, but still legible)», and «give the output section a background texture/slightly
	// different color to differentiate it more from the input bar».
	test("an empty output section says what it is until the first command, on a ground of its own", async () => {
		await withApp(async (app) => {
			const { page } = app;
			await page.evaluate(() => window.datum.shell.open('collect'));
			await page.locator(`${BAR} input:not([data-starting])`).waitFor();
			await unfold(page);
			const empty = page.locator(`${BAR} .section.output .empty`);
			await empty.waitFor();
			assert.match(await empty.innerText(), /output section/i);
			const ground = (sel) => page.locator(`${BAR} ${sel}`).evaluate((el) => getComputedStyle(el).backgroundColor);
			const [output, input, bar] = [await ground('.section.output .roll'), await ground('.section.input'), await ground('')];
			const drawn = input === 'rgba(0, 0, 0, 0)' ? bar : input;
			assert.notEqual(output, drawn, 'the output section is on the input row\'s ground');
			assert.notEqual(output, 'rgba(0, 0, 0, 0)');

			await page.locator(`${BAR} input`).fill('moment tea');
			await page.locator(`${BAR} input`).press('Enter');
			await page.locator(`${BAR} .section.output .group`).waitFor();
			assert.equal(await empty.count(), 0, 'the empty words stayed beside a command');
			assert.deepEqual(app.errors, []);
		}, FRESH_DESKTOP);
	});

	// What it HAS and DOES, not its sentences (vividn, 2026-10-28: «seems like tests that quote word for word are kind
	// of useless»): the copy is his to change without a test following it.
	// The docs are a button since da-0d8l6, opening the docs place: `docs.test.mjs`.
	// The guide for agents is in the «Integrate with AI» modal since da-rlxux.
	// Home (da_2gugwb0d), vividn's design session, 2026-12-11: the database's name big in the middle, the chooser it is,
	// and «big clickable sections each with their own icon», «start tracking ->» filled on the right, in the middle.
	const SECTIONS = ['Tutorial', 'Account & Sync', 'Docs', 'Start tracking', 'Integrate with AI', 'Why track?'];
	const LINKS = ['https://github.com/vividn/datum'];
	const home = (page) => page.locator('.host.welcome .home');
	const section = (page, name) => home(page).getByRole('button', { name, exact: true });

	for (const [what, device] of [
		['a phone', FRESH_PHONE],
		['a desktop', FRESH_DESKTOP]
	])
		test(`on ${what}, Home is the database's name, the chooser, over six sections two abreast, Start tracking filled on the right in the middle, local first and the repo at the foot, all on the first screen`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				await home(page).waitFor();
				assert.equal(await home(page).locator('.brand .name').innerText(), 'datum');
				// It opens the bar's database picker (da_mrpfl0fl), a toggle and no menu.
				assert.equal(await home(page).locator('.brand').getAttribute('aria-expanded'), 'false');
				// The clock under the name, over the motto (da_u9bp5gq9).
				const [brand, clock, motto] = await Promise.all(['.brand', '.clock', '.motto'].map((at) => home(page).locator(at).boundingBox()));
				assert.ok(brand.y + brand.height <= clock.y && clock.y + clock.height <= motto.y, 'the clock is not between the name and the motto');
				assert.deepEqual(await home(page).locator('nav button').evaluateAll((all) => all.map((b) => b.getAttribute('aria-label'))), SECTIONS);
				// Each with its icon.
				assert.equal(await home(page).locator('nav button svg path').count(), SECTIONS.length);
				const box = async (name) => section(page, name).boundingBox();
				const [account, track, docs, ai] = await Promise.all(['Account & Sync', 'Start tracking', 'Docs', 'Integrate with AI'].map(box));
				assert.ok(track.x > docs.x && Math.abs(track.y - docs.y) < 2 && track.y > account.y && track.y < ai.y, 'Start tracking is not right, middle');
				const [filled, ground, accent] = await section(page, 'Start tracking').evaluate((button) => {
					const probe = button.parentElement.appendChild(document.createElement('div'));
					probe.style.color = 'var(--accent)';
					const accent = getComputedStyle(probe).color;
					probe.remove();
					return [getComputedStyle(button).backgroundColor, getComputedStyle(button.previousElementSibling).backgroundColor, accent];
				});
				assert.equal(filled, accent);
				assert.notEqual(ground, accent);
				assert.match(await home(page).locator('footer').innerText(), /local first/i);
				assert.deepEqual(await home(page).getByRole('link').evaluateAll((all) => all.map((a) => [a.getAttribute('href'), a.target])), LINKS.map((l) => [l, '_blank']));
				// No worded button but the sections: no «Close welcome» (da-6tk9t), no sign-in of its own (Account's).
				const worded = await home(page).getByRole('button').evaluateAll((all) => all.map((b) => b.getAttribute('aria-label') ?? b.textContent.trim()));
				assert.deepEqual(worded, ['database: datum — pick a database', ...SECTIONS]);
				// The bar's chooser is still the one its name finds (da_68dhq5vo), hidden with the bar under Home (da_ny50xf4t).
				assert.equal(await page.getByRole('button', { name: /choose a database/, includeHidden: true }).count(), 1);
				// The first screen: nothing scrolls.
				const fit = await page.locator('.host.welcome').evaluate((host) => {
					let el = host.querySelector('.home');
					while (el && getComputedStyle(el).overflowY === 'visible') el = el.parentElement;
					return { tall: el.scrollHeight - el.clientHeight, wide: el.scrollWidth - el.clientWidth };
				});
				assert.deepEqual(fit, { tall: 0, wide: 0 });
				assert.deepEqual(app.errors, []);
			}, device);
		});

	test('each section opens its place: Start tracking the catalog in Fields, Account & Sync the Sync tab, Docs the docs, Integrate with AI and Why track? their sheets, Tutorial the tutorial database', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await section(page, 'Start tracking').click();
			await until(() => front(page), ([name]) => name === 'fieldlist');
			await page.locator('.host[data-widget="fieldlist"] h3', { hasText: 'What do you want to track?' }).waitFor();
			assert.equal(await page.locator('dialog.sheet[data-place], [data-layout="setup"]').count(), 0, 'no setup place or tab');
			await page.evaluate(() => window.datum.shell.open('welcome'));
			await section(page, 'Account & Sync').click();
			await until(() => front(page), ([name]) => name === 'sync');
			await page.locator('section.pane[data-title="sync"] .actions.account').waitFor();
			await page.evaluate(() => window.datum.shell.open('welcome'));
			await section(page, 'Docs').click();
			await page.locator('dialog.sheet[open][data-place="docs"]').waitFor();
			await page.keyboard.press('Escape');
			await page.locator('dialog.sheet[data-place="docs"]').waitFor({ state: 'detached' });
			for (const [name, sheet] of [
				['Integrate with AI', 'dialog[data-ai]'],
				['Why track?', 'dialog[data-why]']
			]) {
				await section(page, name).click();
				await page.locator(sheet).waitFor();
				if (name === 'Why track?') {
					// vividn's own words (da_2n47nbjj): his first sentence and his last
					const words = await page.locator(sheet).innerText();
					assert.ok(words.includes('Data are the path to truth.'), words);
					assert.ok(words.includes('The choice and the data stay yours.'), words);
				}
				await page.keyboard.press('Escape');
				await page.locator(sheet).waitFor({ state: 'detached' });
			}
			await Promise.all([page.waitForURL((url) => url.searchParams.get('db') === 'tutorial'), section(page, 'Tutorial').click()]);
		}, FRESH_DESKTOP);
	});

	test('Account says sign in while signed out, and signed in once signed in, its icon filled', async () => {
		await withApp(async (app) => {
			const { page } = app;
			const account = section(page, 'Account & Sync');
			const said = async () => [await account.locator('span').innerText(), await account.locator('svg').evaluate((s) => getComputedStyle(s).fill)];
			const [out, hollow] = await said();
			assert.equal(out, 'Sign in to sync between devices');
			assert.equal(hollow, 'none');
			await page.evaluate(() => {
				localStorage.setItem('datum.account', JSON.stringify({ held: '{}', key: 'a'.repeat(64) }));
				window.dispatchEvent(new StorageEvent('storage', { key: 'datum.account' }));
			});
			await until(said, ([words]) => words === 'Signed in');
			assert.notEqual((await said())[1], 'none');
			assert.deepEqual(app.errors, []);
		}, FRESH_DESKTOP);
	});

	// vividn, 2026-12-29: «let's remove the animation of the logo going into and out of the bottom on the home tab» (da_ihf039mc).
	for (const width of [375, 1280])
		test(`at ${width}px, leaving Home and returning, each name is at its place from the first frame, and nothing moves it`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				await home(page).waitFor();
				await settled(page);
				for (const [name, where] of [['collect', '.root-bar .brand'], ['welcome', '.host.welcome .brand']]) {
					// Both names at each of ten frames from the switch on: an animation begun in the first one's callbacks shows in the next.
					const frames = await page.evaluate(async (name) => {
						const read = () =>
							Object.fromEntries(
								['.root-bar .brand', '.host.welcome .brand'].map((where) => {
									const el = document.querySelector(where);
									if (!el?.checkVisibility()) return [where, null];
									const { x, y, width, height } = el.getBoundingClientRect();
									const menu = el.closest('.brand-menu');
									return [where, { box: [x, y, width, height], moving: document.getAnimations().filter((a) => menu.contains(a.effect.target)).length }];
								})
							);
						const frame = () => new Promise(requestAnimationFrame);
						const inFront = () => {
							const { tabs, active } = window.datum.layout.current().root;
							return tabs[active].layout === name;
						};
						const opened = window.datum.shell.open(name);
						do await frame();
						while (!inFront());
						const frames = [read()];
						while (frames.length < 10) {
							await frame();
							frames.push(read());
						}
						await opened;
						window.__names = read;
						return frames;
					}, name);
					await settled(page);
					const rest = await page.evaluate(() => window.__names());
					assert.ok(rest[where], `${name} in front draws no ${where}`);
					for (const [i, seen] of frames.entries())
						for (const [which, at] of Object.entries(rest)) {
							const why = `${name}, frame ${i + 1}, ${which}: ${JSON.stringify(seen[which])}, at rest ${JSON.stringify(at)}`;
							assert.equal(!seen[which], !at, why);
							if (!at) continue;
							assert.equal(seen[which].moving, 0, why);
							assert.ok(seen[which].box.every((v, k) => Math.abs(v - at.box[k]) <= 1), why);
						}
				}
				assert.deepEqual(app.errors, []);
			}, { ...FRESH_DESKTOP, viewport: { width, height: 800 } });
		});

	// Help has its own front page (da_2gugwb0d): Home's sections are Home's alone.
	test("Help's front page is its own line and what datum is, none of Home's sections", async () => {
		await withApp(async ({ page }) => {
			await page.evaluate(() => window.datum.shell.open('help'));
			const help = page.locator('.host[data-widget="help"]');
			await help.locator('p.quiet + p.about').waitFor();
			assert.equal(await help.locator('nav, button[data-open]').count(), 0);
			assert.match(await help.innerText(), /Track what matters to you/);
		}, DESKTOP);
	});
	// da-rlxux, vividn, 2026-11-12: «an "integrate with AI" button that pops up a modal with an explanation as well
	// as … a copyable prompt to paste into a chat ai», and since da-ozti7, vividn, 2026-12-07: «It is much too wordy»:
	// his lines, two prompts each with its Copy, and two code buttons. A prompt names datum.day, whose head points an
	// agent at the guide. Since da-2bhpz (vividn, 2026-12-07): «just be a copy icon and put inside the code block on
	// the righthand side», with no double outline (the rule itself is da-1azds's), the second prompt with its please. Since
	// da_lbzk9v11 (vividn, 2026-12-14: «first be two buttons side by side for the two sections, each with their own
	// icon»), it opens on the two, an icon over each title, and each shows its section with a way back.
	for (const [what, device] of [
		['a phone', FRESH_PHONE],
		['a desktop', FRESH_DESKTOP]
	])
		test(`on ${what}, Integrate with AI opens on two section buttons side by side, each showing its section, its prompt copied by the icon in its box; back, ×, Escape and the backdrop`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				await page.evaluate(() => {
					window.__copied = [];
					Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: (t) => (window.__copied.push(t), Promise.resolve()) } });
				});
				const button = page.locator('.host.welcome').getByRole('button', { name: 'Integrate with AI', exact: true });
				const sheet = page.locator('dialog[data-ai]');
				const picks = sheet.locator('.pick button');
				const opened = async () => {
					await button.click();
					await sheet.waitFor();
					assert.equal(await sheet.evaluate((d) => d.open && d.matches(':modal')), true, 'not a modal');
				};
				const READ = 'First read all of https://datum.day/agents.md: it has what you need.';
				const HELP = `Please help me collect and analyze data on myself using datum.day. ${READ}`;
				const SELF = `Please start collecting data on yourself using datum.day, and share it with me. ${READ}`;
				/** The section's lines, as a reader sees them. */
				const shown = () => sheet.locator('h2, p, pre').evaluateAll((els) => els.map((e) => e.innerText.trim()));

				// It opens a sheet, so wears the `›`; a copy does not change the database, so carries no `run`.
				assert.equal(await button.getAttribute('data-act'), 'open');
				await opened();
				// Two buttons, side by side, each an icon over its title, and nothing of either section yet.
				assert.deepEqual(await picks.allInnerTexts(), ['AI helps with your data', 'AI collects data on itself']);
				const [l, r] = await picks.evaluateAll((bs) =>
					bs.map((b) => {
						const box = b.getBoundingClientRect();
						const icon = b.querySelector('svg').getBoundingClientRect();
						const title = b.querySelector('span').getBoundingClientRect();
						return { top: box.top, left: box.left, right: box.right, over: icon.bottom <= title.top, wide: icon.width };
					})
				);
				assert.ok(l.top === r.top && l.right < r.left && l.over && r.over && l.wide >= 48, JSON.stringify([l, r]));
				assert.deepEqual(await shown(), []);

				const copy = sheet.getByRole('button', { name: 'Copy the prompt', exact: true });
				for (const [title, lines, text] of [
					[
						'AI helps with your data',
						[
							'AI helps with your data',
							'An AI can help you get set up, analyze your data, or build connectors to other data sources.',
							HELP,
							'',
							'If it gives you commands, paste them into the empty row at the bottom of Collect:',
							'Open Collect',
							'And give them a code to access your data:',
							'AI read-only code AI read/write code'
						],
						HELP
					],
					['AI collects data on itself', ['AI collects data on itself', 'AI agents love collecting data on themselves too!', SELF, ''], SELF]
				]) {
					await picks.filter({ hasText: title }).click();
					await until(shown, (s) => JSON.stringify(s) === JSON.stringify(lines));
					// The icon inside its box at the right, the text wrapping short of it.
					const at = await copy.evaluate((b) => {
						const pre = b.parentElement.querySelector('pre');
						const range = document.createRange();
						// Each word's own edge: a space hanging at a line's end is not text under the icon.
						const words = [...pre.firstChild.data.matchAll(/\S+/g)].flatMap((m) => {
							range.setStart(pre.firstChild, m.index);
							range.setEnd(pre.firstChild, m.index + m[0].length);
							return [...range.getClientRects()];
						});
						const box = pre.getBoundingClientRect();
						const icon = b.getBoundingClientRect();
						const text = Math.max(...words.map((r) => r.right));
						return { inside: icon.top >= box.top && icon.bottom <= box.bottom && icon.right <= box.right, right: box.right - icon.right, short: icon.left - text };
					});
					assert.ok(at.inside && at.right < 12 && at.short >= 0, JSON.stringify(at));
					assert.equal(await copy.getAttribute('data-act'), 'copy');
					await copy.click();
					await until(() => page.evaluate(() => window.__copied.at(-1)), (c) => c === text);
					await until(() => sheet.getByRole('status').allTextContents(), (s) => s.map((t) => t.trim()).join('|') === 'Copied ✓|');
					// Back to the two.
					await sheet.getByRole('button', { name: '‹ back', exact: true }).click();
					await until(() => picks.count(), (n) => n === 2);
				}
				await picks.first().click();

				await sheet.getByRole('button', { name: 'close' }).click();
				await sheet.waitFor({ state: 'detached' });
				await opened();
				// It opens on the two again, whichever section was shown.
				assert.equal(await picks.count(), 2);
				await page.keyboard.press('Escape');
				await sheet.waitFor({ state: 'detached' });
				await opened();
				await page.mouse.click(2, 2);
				await sheet.waitFor({ state: 'detached' });

				// To the prompt, where the setup an AI wrote is pasted (da_cfuogjoe): Home has none.
				await opened();
				await picks.first().click();
				const toPrompt = sheet.getByRole('button', { name: 'Open Collect', exact: true });
				assert.equal(await toPrompt.getAttribute('data-act'), 'open');
				await toPrompt.click();
				await sheet.waitFor({ state: 'detached' });
				await until(() => front(page), ([name]) => name === 'collect');
				await until(() => page.locator(`${BAR} input`).evaluate((box) => box === document.activeElement), (focused) => focused);
				assert.deepEqual(app.errors, []);
			}, device);
		});

	test('welcome is swapped by its tab’s «Choose layout»; the others stay, and the «⋯» brings it back (da_i6mpb36b)', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await rootMenuButton(page).click();
			await page.getByRole('menuitem', { name: 'Choose layout' }).click();
			await page.getByRole('menuitem', { name: 'settings', exact: true }).click();
			const swapped = 'settings,fieldlist,collect,analyze,sync';
			await until(() => rootNames(page), (names) => names.join() === swapped);

			await app.reload();
			assert.deepEqual((await rootNames(page)).join(), swapped);

			await more(page, 'docs');
			await until(() => rootNames(page), (names) => names.join() === 'settings,fieldlist,collect,docs,analyze,sync');
			await more(page, 'Home');
			await rootTab(page, 'welcome').waitFor();
			await page.locator('.host.welcome .home nav').waitFor();
			assert.deepEqual(app.errors, []);
		}, FRESH_DESKTOP);
	});

	test('a pane splits the way it says: layout mode, the pane\'s name, Split', async () => {
		await withApp(async ({ page }) => {
			assert.equal(await pane(page, 'tail').locator('button.add').count(), 0);
			await manage(page, 'tail', 'split: a new pane to the right');
			await titledPane(page, 'empty').waitFor();
		}, { ...FRESH_DESKTOP, home: ON_COLLECT });
	});
});

describe('a device that has been here', () => {
	test('keeps the tabs it had, and the tree under them', async () => {
		for (const [device, name, shown] of [
			[{ ...DESKTOP, desk: null }, 'main', ['dayview', 'tail', 'collect', 'nowview', 'stats']],
			[{ ...FRESH_PHONE, home: 'mobile' }, 'mobile', ['tail', 'nowview', 'collect']]
		])
			await withApp(async ({ page }) => {
				assert.deepEqual(await rootNames(page), [name]);
				assert.deepEqual(await titles(page), shown);
			}, device);
	});

	// da-rgyq8: the second tab was `track` until the widget it holds became
	// the setup widget; and setup went into Fields (da_zv4oi7r4). A device that
	// kept either open opens Fields in its place, and stays so.
	for (const old of ['track', 'setup'])
		test(`with the old ${old} tab open, opens Fields in its place`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				const names = ['welcome', 'fieldlist', 'collect'];
				assert.deepEqual(await rootNames(page), names);
				assert.deepEqual(await front(page), ['fieldlist', 'fieldlist']);
				await app.reload();
				assert.deepEqual(await rootNames(page), names);
				assert.deepEqual(app.errors, []);
			}, { ...DESKTOP, home: { names: ['welcome', old, 'collect'], active: 1 } });
		});

	// vremya on #2692: the common device kept Fields, a first visit's tab, AND the setup tab it made fields on. Both are
	// Fields now: one tab, in front if setup was, nothing else lost, and so after a reload.
	for (const [old, active, at] of [
		['setup', 2, 1],
		['track', 2, 1],
		['setup', 3, 2],
		['setup', 0, 0]
	])
		test(`with Fields and the old ${old} tab open, ${['welcome', 'fieldlist', old, 'collect'][active]} in front, opens one Fields tab`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				const names = ['welcome', 'fieldlist', 'collect'];
				assert.deepEqual(await rootNames(page), names);
				assert.equal((await front(page))[0], names[at]);
				await app.reload();
				assert.deepEqual(await rootNames(page), names);
				assert.equal((await front(page))[0], names[at]);
				assert.deepEqual(app.errors, []);
			}, { ...DESKTOP, home: { names: ['welcome', 'fieldlist', old, 'collect'], active } });
		});

	// Against datum's OWN list of new defaults (layout/defaults.ts), which
	// the harness otherwise empties for a device with a stored list. A device
	// from before the record of shipped tabs it was given counts as given every
	// tab shipped now (da-3eegv, vividn: «sure»), so an early device on `main`
	// alone is asked nothing and keeps it: the tabs are in More.
	test('a device from before the welcome tab keeps its own tabs, unasked', async () => {
		await withApp(async (app) => {
			const { page } = app;
			assert.equal(await page.locator('dialog.confirm').count(), 0);
			assert.deepEqual(await rootNames(page), ['main']);

			await app.reload();
			assert.equal(await page.locator('dialog.confirm').count(), 0);
			assert.deepEqual(await rootNames(page), ['main']);
		}, {
			...DESKTOP,
			home: null,
			prepare: (context) =>
				context.addInitScript(() => {
					if (!localStorage.getItem('datum.layout.root.v1'))
						localStorage.setItem('datum.layout.root.v1', JSON.stringify({ names: ['main'], active: 0 }));
				})
		});
	});
});

// da-rgyq8, vividn: an early user «suggested we call it "setup" widget and I would
// agree». What the app ships says «Track» nowhere but as the verb of the
// sentence that says what datum is (Help's front page, HelpWidget.svelte), of Settings' «Track timezone» (da-yw6o2,
// vividn's word for it) and of the fields widget's button, «Track something new» and «Track <typed>» (da_efcuavj2, vividn's
// words for it): no title, button, tab or help of the widget. The docs the
// docs widget bundles (da-0d8l6) are the repo's `docs/` as written, not the app's
// words, so a chunk that is one (it holds a doc's title line) is not read.
test('the built app says «Track» only as a verb', () => {
	const build = fileURLToPath(new URL('../build', import.meta.url));
	const docs = new URL('../../docs/', import.meta.url);
	const titles = readdirSync(docs, { recursive: true })
		.filter((f) => f.endsWith('.md'))
		.map((f) => readFileSync(new URL(f, docs), 'utf8').split('\n')[0]);
	const said = readdirSync(build, { recursive: true })
		.filter((f) => /\.(js|html)$/.test(f))
		.map((f) => readFileSync(join(build, f), 'utf8'))
		.filter((text) => !titles.some((title) => text.includes(title)))
		.flatMap((text) => text.match(/\bTrack\b(?! timezone| something new| anything you care|\*\*| \$\{).{0,20}/g) ?? []);
	assert.deepEqual([...new Set(said)], ['Track what matters to you']);
});

// da-f7orx, vividn, 2026-11-12: «a way to generate a nice AI code». The modal makes an agent's code with the Sync
// widget's own form (AgentForm.svelte), and a database in no chain starts one first, as its first share does
// (da-5wlnr): `sync chain agent` refuses a copy in none. Since da-ozti7 (vividn, 2026-12-07) two buttons, each opening
// the form for its kind: read-only with no write line and no «write only», read/write with «write access» right under
// «read access», and in both expiry last, 90 days preselected.
describe('AI read-only code and AI read/write code', () => {
	let relay;
	before(async () => (relay = await startRelay()));
	after(() => relay?.stop());

	const chainOf = async (app) => JSON.parse((await app.run(['sync', 'chain', 'list', '--json'])).stdout).chain;

	/** The lines of the form, by their labels' first words, in order. */
	const lines = (form) => form.locator(':scope > .line').evaluateAll((ls) => ls.map((l) => l.textContent.trim().split(':')[0]));

	/** The modal opened, the code button for `write` pressed, saying it starts a chain where `fresh`, and its code made: the card. */
	async function generate(page, fresh, write = false) {
		await page.locator('.host.welcome').getByRole('button', { name: 'Integrate with AI', exact: true }).click();
		const sheet = page.locator('dialog[data-ai]');
		await sheet.getByRole('button', { name: 'AI helps with your data', exact: true }).click();
		await sheet.getByRole('button', { name: write ? 'AI read/write code' : 'AI read-only code', exact: true }).click();
		const form = sheet.locator('form.card.agent');
		await form.waitFor();
		assert.deepEqual(await lines(form), write ? ['Name', 'read access', 'write access', 'expiry'] : ['Name', 'read access', 'expiry']);
		assert.equal(await form.getByLabel('expiry:').inputValue(), '90d');
		assert.deepEqual(await form.getByLabel('read access:').locator('option').allTextContents(), write ? ['all time', 'recent', 'write only'] : ['all time', 'recent']);
		// One make button, of the kind chosen.
		assert.deepEqual(await form.locator('button[type="submit"]').allTextContents(), [write ? 'make read/write code' : 'make read-only code']);
		if (write) {
			await form.getByLabel('read access:').selectOption('write');
			assert.deepEqual(await form.locator('button[type="submit"]').allTextContents(), ['make write-only code']);
			await form.getByLabel('read access:').selectOption('full');
			// Its own entries unless the person chooses any (da-10145).
			assert.equal(await form.getByLabel('write access:').inputValue(), 'own');
		}
		assert.equal(await sheet.getByText('starts its sync chain first').count(), fresh ? 1 : 0);
		// Its fields are drawn on the page's ground, as the Sync widget's are, never the browser's white (da-cjfz6).
		const ground = await form.getByLabel('Name').evaluate((input) => {
			const probe = input.parentElement.appendChild(document.createElement('span'));
			probe.style.background = 'var(--page)';
			const page = getComputedStyle(probe).backgroundColor;
			probe.remove();
			return { input: getComputedStyle(input).backgroundColor, page };
		});
		assert.equal(ground.input, ground.page);
		assert.notEqual(ground.input, 'rgb(255, 255, 255)');
		await form.getByLabel('Name').fill('claude');
		await form.locator('button[type="submit"]').click();
		const card = sheet.locator('.agentcode');
		assert.match((await card.locator('.ticket').textContent()).trim(), /^datum-agent:[A-Z2-7]+$/);
		// What the code lets it do, and until when.
		assert.equal(
			(await card.locator('.can').textContent()).trim(),
			write ? 'A writer: it reads everything and writes entries. It changes and deletes only the entries it made.' : 'A reader: it reads everything and writes nothing.'
		);
		const on = await page.evaluate(() => new Date(Date.now() + 90 * 864e5).toLocaleDateString([], { dateStyle: 'medium' }));
		assert.ok((await card.textContent()).includes(on), on);
		// The chain started, the line saying it would goes.
		assert.equal(await sheet.getByText('starts its sync chain first').count(), 0);
		// The code alone, no CLI command beside it (da_z6l4j335), copied by the icon in its box, as the prompts are (da-2bhpz).
		assert.equal(await card.locator('pre').count(), 1);
		assert.ok(!(await card.textContent()).includes('datum sync restore'));
		const code = (await card.locator('.ticket pre').textContent()).trim();
		await page.evaluate(() => {
			window.__copied = [];
			Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: (t) => (window.__copied.push(t), Promise.resolve()) } });
		});
		const icon = card.getByRole('button', { name: 'Copy the code', exact: true });
		assert.equal(await icon.getAttribute('data-act'), 'copy');
		await icon.click();
		await until(() => page.evaluate(() => window.__copied.at(-1)), (c) => c === code);
		// Said on the button pressed, for about two seconds, and not on the prompt's above it.
		const said = () => sheet.locator('.copyable button').evaluateAll((bs) => bs.map((b) => b.innerText.trim()));
		await until(said, (s) => s.join('|') === '|Copied ✓');
		await until(said, (s) => s.join('|') === '|');
	}

	test('on a database in no chain, it starts one, says so, and makes a read-only code; 90 days preselected', async () => {
		await withWallClock(
			async (app) => {
				assert.equal(await chainOf(app), null);
				await generate(app.page, true);
				assert.notEqual(await chainOf(app), null);
				// The invite that started it, never shown, admits a reader at most (da-ca5r3).
				const records = (await app.run(['sync', 'pipe', 'records'])).stdout.trim().split('\n').map((l) => JSON.parse(l).effect);
				assert.equal(records.find((e) => e.type === 'invite')?.caps?.role, 'reader');
				assert.deepEqual(app.errors, []);
			},
			{ ...FRESH_DESKTOP, prepare: relayed(relay) }
		);
	});

	test('on a database whose sync status cannot be read, it says so, and offers the code once it can be (da_a4w01ldx)', async () => {
		await withApp(async (app) => {
			const { page } = app;
			assert.equal((await app.run(['sync', 'new-invite'])).code, 0);
			await statusUnread(page, 'datum');
			await page.locator('.host.welcome').getByRole('button', { name: 'Integrate with AI', exact: true }).click();
			const sheet = page.locator('dialog[data-ai]');
			await sheet.getByRole('button', { name: 'AI helps with your data', exact: true }).click();
			const button = sheet.getByRole('button', { name: 'AI read-only code', exact: true });
			await button.click();
			assert.match(await sheet.getByRole('alert').innerText(), /^Couldn’t read datum’s sync state: .*no such luck/);
			assert.equal(await sheet.locator('form.card.agent').count(), 0);
			await page.evaluate(() => (window.__unread = false));
			await button.click();
			await sheet.locator('form.card.agent').waitFor();
			assert.doesNotMatch(await sheet.innerText(), /syncs with nothing yet|Couldn’t read/);
		}, FRESH_DESKTOP);
	});

	test('on a chained database, it makes a read/write code in that chain and starts no other', async () => {
		await withWallClock(
			async (app) => {
				assert.equal((await app.run(['sync', 'new-invite'])).code, 0);
				const chain = await chainOf(app);
				assert.notEqual(chain, null);
				await generate(app.page, false, true);
				assert.equal(await chainOf(app), chain);
				assert.deepEqual(app.errors, []);
			},
			{ ...FRESH_DESKTOP, prepare: relayed(relay) }
		);
	});

	// da-9ov2k, vividn, 2026-12-01: «it should go on it's own line rather than being this long span (it looks bad on
	// mobile with the line breaks)». At 390×844 every line of the form fits, each part on one row, at every access.
	test('on a phone, each line of the form fits, nothing broken inside a label', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await page.locator('.host.welcome').getByRole('button', { name: 'Integrate with AI', exact: true }).click();
			const sheet = page.locator('dialog[data-ai]');
			await sheet.getByRole('button', { name: 'AI helps with your data', exact: true }).click();
			await sheet.getByRole('button', { name: 'AI read/write code', exact: true }).click();
			const form = sheet.locator('form.card.agent');
			await form.getByRole('button', { name: 'all fields' }).click();
			await form.getByLabel('fields', { exact: true }).waitFor();
			/** Every word of a line or a button that wraps onto a second row, and anything wider than the form. */
			const broken = () =>
				form.evaluate((f) => {
					const texts = [...f.querySelectorAll('.line, .actions')].flatMap((el) => {
						const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT, { acceptNode: (n) => (n.parentElement.closest('select') || !n.data.trim() ? 2 : 1) });
						const found = [];
						while (walk.nextNode()) found.push(walk.currentNode);
						return found;
					});
					const wrapped = texts.filter((t) => {
						const r = document.createRange();
						r.selectNodeContents(t);
						return new Set([...r.getClientRects()].map((x) => Math.round(x.top))).size > 1;
					});
					const wide = f.scrollWidth > f.clientWidth ? [`form ${f.scrollWidth} > ${f.clientWidth}`] : [];
					return [...wrapped.map((t) => t.data.trim()), ...wide, ...(document.documentElement.scrollWidth > innerWidth ? ['page'] : [])];
				});
			assert.equal(await page.evaluate(() => innerWidth), 390);
			const access = form.getByLabel('read access:');
			for (const level of ['full', 'light', 'write']) {
				await access.selectOption(level);
				if (level === 'light') {
					await form.getByLabel('how recent').selectOption('custom');
					await form.getByLabel('expiry:').selectOption('custom');
				}
				assert.deepEqual(await broken(), [], level);
			}
			assert.deepEqual(app.errors, []);
		}, FRESH_PHONE);
	});
});
