// The tutorial's frame (da-6cvrd): a database of its own, «tutorial», that
// the welcome's «Tutorial» button switches to.
//
// The bead's own «done when», on a phone and a fresh datum.day: the tap
// recolors the app, Home shows the way back, going back lands
// on «datum» untouched — no tutorial entry in it, and its own tabs — and a
// second visit to «tutorial» keeps what was there. `sync` there is refused.
//
// One of 4 files split from tutorial.test.mjs by topic, so each stays well
// inside test.mjs's 300 s file cap (da-5rpcr); the helpers they share are
// support/tutorial.mjs.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { ready, startApp, stopApp, withApp } from './support/app.mjs';
import { PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';
import { ICONS } from '../src/lib/layout/icons.ts';
import { LESSON_NAMES, tabs, front, press, viaSwitcher, lessonTab, tabLabel } from './support/tutorial.mjs';

before(startApp);
after(stopApp);

const hue = (page) => page.evaluate(() => document.documentElement.style.getPropertyValue('--hue'));

const db = (page) => page.evaluate(() => new URLSearchParams(location.search).get('db'));

test('the Tutorial button opens the tutorial database, and the way back leaves datum untouched', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			const home = await tabs(page);
			const datumHue = await hue(page);
			// `tabs` reads «Home» as the tutorial's `home`, whose tab says it too.
			assert.deepEqual(home, ['home', 'Fields', 'Collect', 'Analyze', 'Sync'], 'a fresh datum.day opens on the welcome');

			await press(page, 'Tutorial', 'tutorial');
			assert.equal(await db(page), 'tutorial');
			assert.notEqual(await hue(page), datumHue, 'the app is recolored');
			assert.deepEqual(await tabs(page), LESSON_NAMES, 'its lessons, in order');
			// A game's tab says its shape, its heading its scene (da-je8ju, vividn, 2026-11-10: «change the tab titles in the
			// tutorial (so what appears on the tabs, leave the headings as they are): moment, on/off, change»).
			assert.deepEqual(
				await page.locator('.root-bar [role="tab"]').allInnerTexts(),
				['Home', 'moment', 'on/off', 'change', 'Conclusion']
			);
			// Each game's tab wears its scene (da_68h3ifgo, vividn, 2026-12-14: «a coffee cup for the moment page, a tv for
			// on/off and a house for change»).
			const icons = await page.locator('.root-bar [role="tab"]').evaluateAll((tabs) =>
				tabs.map((t) => t.querySelector('.icon path')?.getAttribute('d'))
			);
			assert.deepEqual(icons.slice(1, 4), [ICONS.cup, ICONS.tv, ICONS.home]);
			for (const [tab, heading] of [['moment', 'Moments in a Café'], ['on-off', 'Turn the TV off'], ['change', 'Change of scenery']]) {
				await lessonTab(page, tab).click();
				await page.locator(`[data-pane="${tab}-about"] .text h4`, { hasText: heading }).waitFor();
			}
			// Home is datum's (da_26ge15ui): the database picker, naming this one, and no control panel (da_3lfcvrct).
			await lessonTab(page, 'home').click();
			await page.getByRole('button', { name: 'database: tutorial — pick a database', exact: true }).waitFor();
			await page.locator('.prompt-bar').waitFor({ state: 'hidden' }); // after its slide down (da_fnhwvum4)

			// Practice, and the refusal: the kit says the database never syncs.
			assert.equal((await app.run(['occur', 'practice'])).code, 0);
			const sync = await app.run(['sync']);
			assert.notEqual(sync.code, 0, 'sync is refused');
			assert.match(sync.stderr, /never syncs/);

			await viaSwitcher(page, 'datum', null);
			assert.equal(await db(page), null);
			assert.equal(await hue(page), datumHue);
			assert.equal(await page.evaluate(() => document.documentElement.dataset.pointAt), undefined);
			const leaked = JSON.parse((await app.run(['tail', '--json', '-n', '50'])).stdout).rows;
			assert.deepEqual(leaked, [], 'no tutorial entry in datum');

			// Each database's open tabs are its own, both ways and over a reload (vividn, 19:13: «tabs
			// should be per database»).
			assert.deepEqual(await tabs(page), home, "datum's tabs, not the tutorial's");
			assert.equal(await front(page), 'home');
			await app.reload();
			assert.deepEqual(await tabs(page), home, "a reload keeps datum's");

			// A second visit keeps the practice, its tabs, and one copy of each.
			await press(page, 'Tutorial', 'tutorial');
			assert.deepEqual(await tabs(page), LESSON_NAMES, "the tutorial's, not datum's");
			const kept = JSON.parse((await app.run(['tail', 'practice', '--json'])).stdout).rows;
			assert.equal(kept.length, 1, 'the practice entry is kept');
			const layouts = JSON.parse((await app.run(['tail', 'layout', '--json', '-n', '50'])).stdout).rows;
			assert.deepEqual(
				layouts.filter((r) => r.data?.kit_id === 'tutorial').map((r) => r.data.name).sort(),
				[...LESSON_NAMES].sort(),
				'each tab installed once'
			);
			await lessonTab(page, 'moment').click();
			await app.reload();
			assert.deepEqual(await tabs(page), LESSON_NAMES, "a reload keeps the tutorial's");
			assert.equal(await front(page), 'moment');

			// And the way Home's picker shows, the switcher, there and back.
			await viaSwitcher(page, 'datum', null);
			assert.deepEqual(await tabs(page), home);
			await viaSwitcher(page, 'tutorial', 'tutorial');
			assert.equal(await front(page), 'moment', 'with the lesson the reader left in front');
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: null }
	);
});

// A tutorial made before its kit's fields changed has its tabs already, and
// still gets the fields (da-uzyih.4881): the kit installs at every load.
test('a tutorial whose tabs are current still gets a kit field it lacks, at the next load', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			// `until`, not waitForFunction: that takes the promise a run returns as truthy and waits for nothing.
			const listed = () => page.evaluate(() => window.datum.runQuiet(['fields', '--json']).then((r) => r.stdout.includes('"field": "tv"')));
			const tv = (want) => until(listed, (seen) => seen === want);
			await tv(true);
			assert.equal((await app.run(['delete', 'spec:tv'])).code, 0);
			await tv(false); // as in a tutorial from before the kit had it
			await app.reload();
			await tv(true);
			await lessonTab(page, 'on-off').click();
			await page.locator('[data-pane$="-fields"] .fields button[data-field="tv"]').waitFor();
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, query: '?db=tutorial' }
	);
});

// da-vlok0, vividn, 2026-12-06, after watching a newcomer: «let's add a leave tutorial button on the welcome screen of the
// tutorial, and also make it more obvious that you can change dbs … Maybe the leave tutorial button starts a little tour
// about switching databases, that highlights the database switcher». da_26ge15ui made it Home's «Back to datum».
test('«Back to datum», in sight on a phone, goes back to the database it came from and rings the switcher, each time', async () => {
	await withApp(
		async ({ page }) => {
			// The switcher the tour rings: Home's own, first in the page, or the root bar's (da_ny50xf4t, da_i6mpb36b).
			const brand = page.locator('.brand-menu.big .brand, .brand-menu:not(.big) .brand').first();
			/** The tour's sentence, and whether its ring stands round the switcher. */
			const stop = () =>
				brand.evaluate((b) => {
					const ring = document.querySelector('.tour .ring')?.getBoundingClientRect();
					const el = b.getBoundingClientRect();
					const round = !!ring && [ring.left - el.left, ring.top - el.top, el.right - ring.right, el.bottom - ring.bottom].every((d) => Math.abs(d + 4) < 1);
					return { say: document.querySelector('.tour .say p')?.textContent ?? null, round };
				});
			/** Leave by the button, in sight with nothing scrolled, landing on `to`; the switcher's tour there, gone on «done». */
			const leave = async (to) => {
				const button = page.getByRole('button', { name: 'Back to datum', exact: true });
				await button.waitFor();
				const inSight = await button.evaluate((b) => {
					const r = b.getBoundingClientRect();
					return r.bottom <= innerHeight && b.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2));
				});
				assert.ok(inSight, 'the button is in sight, not under the bar or past the fold');
				await press(page, 'Back to datum', to);
				const { say } = await until(stop, (s) => s.round);
				assert.match(say, /database/);
				assert.match(say, /tutorial/);
				await page.locator('.tour').getByRole('button', { name: 'done', exact: true }).click();
				await page.locator('.tour').waitFor({ state: 'detached' });
			};

			// In by the welcome's button, from «notes».
			await press(page, 'Tutorial', 'tutorial');
			await leave('notes');
			// In by the switcher, which says where from itself: the tour again.
			await page.evaluate(() => sessionStorage.clear());
			await viaSwitcher(page, 'tutorial', 'tutorial');
			await leave('notes');
		},
		{ ...PHONE, home: null, query: '?db=notes' }
	);
});

test('«Back to datum» from a tutorial opened by its address goes to datum', async () => {
	await withApp(
		async ({ page }) => {
			await press(page, 'Back to datum', null);
			await page.locator('.tour .ring').waitFor();
		},
		{ ...PHONE, query: '?db=tutorial' }
	);
});

// da_26ge15ui, vividn, 2026-12-14: «for now the main CTA button can be "Lesson 1: Moments in a Café"», in the place and
// style of datum's «Start tracking».
test('Home\'s «Lesson 1: Moments in a Café» opens the moment lesson', async () => {
	await withApp(
		async ({ page }) => {
			await press(page, 'Tutorial', 'tutorial');
			assert.equal(await front(page), 'home');
			const lesson = page.getByRole('button', { name: 'Lesson 1: Moments in a Café', exact: true });
			assert.ok(await lesson.evaluate((b) => b.classList.contains('track')), "in Start tracking's style");
			await lesson.click();
			await until(() => front(page), (f) => f === 'moment');
			await page.locator('[data-pane="moment-lesson"] .game').waitFor();
			assert.equal(await db(page), 'tutorial', 'the same database, another tab');
			assert.deepEqual(await tabs(page), LESSON_NAMES);
		},
		{ ...PHONE, home: null }
	);
});

// da-uzyih.4892, vividn, 2026-10-28: «add advancement buttons at the bottom of every page on the tutorial like there
// is on the introduction. "Next: on/off"». Each names the next lesson as its tab does (da-83y6w).
test('every lesson after Home ends on a button to the next, to the last, which has none', async () => {
	await withApp(
		async ({ page }) => {
			await press(page, 'Tutorial', 'tutorial');
			await page.getByRole('button', { name: 'Lesson 1: Moments in a Café', exact: true }).click();
			const labels = ['Turn the TV off', 'Change of scenery', 'Conclusion'];
			for (const [i, label] of labels.entries()) {
				await until(() => front(page), (f) => f === LESSON_NAMES[i + 1]);
				const next = page.getByRole('button', { name: `Next: ${label}`, exact: true });
				// A game's is the last line of its discussion's text, an action link there (da-s80xg).
				const atEnd = await next.evaluate((b) => !b.nextElementSibling && !!b.closest('.tutorial, .text')?.lastElementChild.contains(b));
				assert.ok(atEnd, `${LESSON_NAMES[i + 1]} ends on the next lesson, ${label}`);
				await next.click();
				await page.waitForFunction(
					(name) => document.querySelector('.root-bar [role="tab"][aria-selected="true"]')?.textContent.trim() === name,
					tabLabel(LESSON_NAMES[i + 2])
				);
			}
			assert.equal(await front(page), 'conclusion');
			await until(() => page.getByRole('button', { name: /^Next:/ }).count(), (n) => n === 0);
		},
		{ ...PHONE, home: null }
	);
});

// da-uzyih.19, vividn, 2026-10-22: «A lot of the information on the welcome screen should go inside the tutorial
// welcome screen instead». da-uzyih.4908, vividn, 2026-10-29: «Let's remove the "first of all" section … The first 3
// paragraphs are fine, but then we should transition to the cafe»: why keep data, the terms and the shapes are
// docs/basics.md, and no tab holds them.
test('no lesson holds why keep data, the terms or the shapes', async () => {
	await withApp(
		async ({ page }) => {
			await press(page, 'Tutorial', 'tutorial');
			for (const tab of LESSON_NAMES.slice(1)) {
				await lessonTab(page, tab).click();
				await until(() => front(page), (f) => f === tab);
				// A game's words are text widgets (da-s80xg), its heading a small one.
				const words = page.locator('.host:is([data-widget="tutorial"], [data-widget="text"]):visible');
				await words.locator('h1, h4').first().waitFor();
				const held = await words.evaluateAll((hosts) =>
					hosts.flatMap((h) => [...h.querySelectorAll('h3, table, ul.shapes')].map((el) => el.outerHTML.slice(0, 60)))
				);
				assert.deepEqual(held, [], `${tab} holds no section, terms table or shapes`);
				const text = await words.allInnerTexts();
				assert.doesNotMatch(text.join('\n'), /why keep data/i);
			}
		},
		{ ...PHONE, home: null }
	);
});

// da-uzyih.4898: a tutorial opened before keeps its first tab, renamed (Home since da_26ge15ui); the tab it was on stays in front. da-uzyih.4908:
// its shapes tab goes, and if it was in front, the café comes to the front. da-uzyih.4930: its occur tab is moment.
// da_68h3ifgo: its input-bar and tabs tabs are the Conclusion.
test('a tutorial opened before: «introduction» and «intro» are «home», «occur» is «moment», «shapes» goes, and its front tab stays, the café for the shapes, the Conclusion for the bar and tabs', async () => {
	await withApp(
		async ({ page }) => {
			await press(page, 'Tutorial', 'tutorial');
			for (const [names, active, expected] of [
				[['introduction', 'occur', 'on-off', 'switch', 'input-bar', 'tabs'], 2, 'on-off'],
				[['intro', 'shapes', 'occur', 'on-off', 'switch', 'input-bar', 'tabs'], 3, 'on-off'],
				[['intro', 'shapes', 'occur', 'on-off', 'switch', 'input-bar', 'tabs'], 1, 'moment'],
				[['intro', 'occur', 'on-off', 'switch', 'input-bar', 'tabs'], 1, 'moment'],
				[['intro', 'occur', 'on-off', 'switch', 'input-bar', 'tabs'], 0, 'home'],
				[['intro', 'occur', 'on-off', 'switch', 'input-bar', 'tabs'], 5, 'conclusion']
			]) {
				await page.evaluate(
					([names, active]) => localStorage.setItem('datum.layout.root.v1.tutorial', JSON.stringify({ names, active })),
					[names, active]
				);
				await page.reload();
				await ready(page);
				await until(() => tabs(page), (t) => JSON.stringify(t) === JSON.stringify(LESSON_NAMES));
				assert.equal(await front(page), expected, `${names[active]} in front of ${names}`);
			}
		},
		{ ...PHONE, home: null }
	);
});

// da_68h3ifgo, vividn, 2026-12-14: «Maybe we just have a "Conclusion" tab that tells that more tutorials are coming soon,
// and a button to get back to datum».
test('the Conclusion, the last tab, says more are coming and its «Back to datum» leaves the tutorial', async () => {
	await withApp(
		async ({ page }) => {
			await press(page, 'Tutorial', 'tutorial');
			assert.equal((await tabs(page)).at(-1), 'conclusion');
			await lessonTab(page, 'conclusion').click();
			const pane = page.locator('.host[data-widget="tutorial"]:visible');
			await pane.locator('h1', { hasText: 'Conclusion' }).waitFor();
			await pane.getByText('More tutorials are coming soon.').waitFor();
			await Promise.all([
				page.waitForURL((url) => url.searchParams.get('db') === null),
				pane.getByRole('button', { name: 'Back to datum', exact: true }).click()
			]);
			await ready(page);
			await page.locator('.tour .ring').waitFor();
		},
		{ ...PHONE, home: null }
	);
});
