// The bar as shown is the command that runs (da-6xpff).
//
// vividn, 2026-12-02: «the contents of the input bar--pills + typed text as
// shown should be the command that gets run». So a field pill stands before
// every flag pill whatever order they came in, a field pill with nothing typed
// before it heads the line, Enter runs it alone, and a word typed after it is
// its argument: «if `hello` is a change field, then a typed tail should infact
// change it to the tail state. tail can be typed before it, (or the tail
// command in the command pallette, which should always put it's pills first)».

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { seedLines, startApp, stopApp, withApp as withAnyApp } from './support/app.mjs';
import { along, draft, widgetPane } from './support/layout.mjs';
import { drawnLine } from './support/bar.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const BAR = '.prompt-bar';
const PAGE = JSON.stringify(along('column', widgetPane('repl', 'cli'), widgetPane('bar', 'widgetbar')));
const SEED = ['setup coffee --kind moment', 'setup hello --kind change', 'moment coffee -y', 'change hello quiet -y'];

const COLLECT = 'main section.pane[data-pane="bar"] .collect';
/** Hold a field in collect: its pill on the bar. */
const hold = async (page, field) => {
	await page.locator(`${COLLECT} [data-field="${field}"]`).click({ button: 'right' });
	await page.locator(`${BAR} .pill.field`).waitFor();
};
/** Type `words` into the segment after every pill. */
const typeAfter = async (page, words) => {
	await page.locator(`${BAR} .segment.last`).click();
	await page.keyboard.type(words);
};
/** The bar's text as shown, each pill its text as the line says it. */
const shown = (page) =>
	page.evaluate(() => {
		const pills = window.datum.bar.pills();
		return [...document.querySelector('.prompt-bar .run').children]
			.map((el, i) => ({ el, i, order: Number(getComputedStyle(el).order) }))
			.sort((a, b) => a.order - b.order || a.i - b.i)
			.map(({ el }) => {
				// Less a pill's zero-width stand-in on a touch screen (da-tv0ba), which is not drawn.
				if (el.tagName === 'INPUT') return el.value.replaceAll('\u200b', '').trim();
				if (el.classList.contains('segment')) return el.firstElementChild.textContent.trim();
				const label = el.querySelector('.pill .label')?.textContent;
				if (label === undefined) return '';
				return pills.find((p) => el.querySelector(`.pill.${p.kind}`))?.text ?? label;
			})
			.filter(Boolean)
			.join(' ');
	});
/** Enter, and the line it ran, which must be what the bar showed. */
async function enter(app) {
	const { page } = app;
	const before = await shown(page);
	const last = () => page.evaluate(() => JSON.stringify(window.datum.bar.last()));
	const was = await last();
	await page.locator(`${BAR} input`).press('Enter');
	await until(last, (l) => l !== was);
	const { line, result } = await page.evaluate(() => window.datum.bar.last());
	assert.equal(result.code, 0, result.stderr);
	assert.equal(line, before, 'the line run is not the bar as shown');
	return line;
}
/** The field's entries, newest first. */
const rows = async (app, field) => (await app.entries()).filter((e) => e.field === field);

for (const [screen, viewport, device] of [
	['desktop', { width: 1000, height: 800 }, {}],
	['phone', { width: 390, height: 844 }, { isMobile: true, hasTouch: true }]
]) {
	const withApp = (fn) =>
		withAnyApp(
			async (app) => {
				await seedLines(app, SEED);
				await fn(app);
				assert.deepEqual(app.errors, []);
			},
			{ viewport, device, prepare: (context) => context.addInitScript(draft, PAGE) }
		);

	describe(`on a ${screen}`, () => {
		test('a lone field pill and Enter logs one entry', async () => {
			await withApp(async (app) => {
				await hold(app.page, 'coffee');
				assert.equal(await enter(app), 'coffee');
				await until(() => rows(app, 'coffee'), (r) => r.length === 2);
			});
		});

		test('a `-qq` pill then a field held shows the field first and runs `<field> -qq`', async () => {
			await withApp(async (app) => {
				const { page } = app;
				await page.evaluate(() => window.datum.bar.setPills([{ id: 'q', kind: 'note', text: '-qq' }]));
				await hold(page, 'coffee');
				assert.deepEqual(await drawnLine(page), ['[coffee]', '[-qq]']);
				assert.equal(await enter(app), 'coffee -qq');
				await until(() => rows(app, 'coffee'), (r) => r.length === 2);
			});
		});

		test('a field pill and typed `abc=123` logs the field with that data', async () => {
			await withApp(async (app) => {
				await hold(app.page, 'coffee');
				await typeAfter(app.page, 'abc=123');
				assert.equal(await enter(app), 'coffee abc=123');
				const [row] = await until(() => rows(app, 'coffee'), (r) => r.length === 2);
				assert.deepEqual(row.data, { abc: 123 });
			});
		});

		test('a change field pill then typed `tail` logs the state `tail`', async () => {
			await withApp(async (app) => {
				await hold(app.page, 'hello');
				await typeAfter(app.page, 'tail');
				assert.equal(await enter(app), 'hello tail');
				await until(() => rows(app, 'hello'), (r) => r[0]?.state === 'tail');
			});
		});

		test('`tail` typed before the field pill tails the field', async () => {
			await withApp(async (app) => {
				const { page } = app;
				await hold(page, 'hello');
				await page.locator(`${BAR} input`).click();
				await page.locator(`${BAR} input`).press('Home');
				await page.keyboard.type('tail');
				assert.equal(await enter(app), 'tail hello');
				assert.equal((await rows(app, 'hello')).length, 1, 'tail logged');
			});
		});

		test('the palette’s `tail` under a field pill stands first', async () => {
			await withApp(async (app) => {
				const { page } = app;
				await hold(page, 'hello');
				// The pill opens the palette (da-lnirx), drawn a frame later: wait for it. Pressing `❯`
				// meanwhile is its × with a pill held, which clears the line (the staging red, da-u8w5s).
				await page.locator(`${BAR} #bar-commands button[data-command="tail"]`).click();
				await until(() => shown(page), (l) => l.startsWith('tail'));
				assert.equal(await shown(page), 'tail hello');
				assert.equal(await enter(app), 'tail hello');
			});
		});
	});
}
