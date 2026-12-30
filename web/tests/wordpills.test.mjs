// A word typed on the CLI tab turns into its pill in place (da_3p53aqmd).
//
// vividn, 2026-12-30: «As you're typing in the cli, if you enter a word and
// it's a valid token we can transform it into its normal pill/input bar
// graphic. Allow this to be toggleable though in the cli.»

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { seedLines, sharedApp, startApp, stopApp } from './support/app.mjs';
import { drawnLine } from './support/bar.mjs';
import { DESKTOP, ONE_PANE, PHONE, settingsDoor } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const BAR = '.prompt-bar';
const SEED = [
	"setup coffee --kind moment --color '#ffa500'",
	'setup mood --kind change --states happy,sad --state-color happy=#00aa00',
	'setup tea --kind moment --data-key amount --data-key cups=1'
];

/** The line as drawn, once it is `want`. */
const line = (page, want) => until(() => drawnLine(page), (now) => JSON.stringify(now) === JSON.stringify(want));
/** Enter, and the line that ran. */
async function enter(app) {
	const was = await app.page.evaluate(() => window.datum.bar.last()?.ranAt);
	await app.page.keyboard.press('Enter');
	return (await until(() => app.page.evaluate(() => window.datum.bar.last()), (l) => l && l.ranAt !== was)).line;
}

for (const [screen, { viewport, device }] of [
	['desktop', DESKTOP],
	['phone', PHONE]
]) {
	const shared = sharedApp({ viewport, device });
	const onCli = (fn) =>
		shared.solo(async (app) => {
			await seedLines(app, SEED);
			await app.page.locator(`${BAR} input`).focus();
			await fn(app, app.page, app.page.keyboard);
			assert.deepEqual(app.errors, []);
		}, ONE_PANE);

	describe(`on a ${screen}`, () => {
		test('a word turns into the bar’s own pill as a space ends it, and the text typed is what runs', async () => {
			await onCli(async (app, page, keys) => {
				await keys.type('moment coffee');
				await line(page, ['moment coffee']);
				await keys.type(' ');
				await line(page, ['moment ', '[coffee]']);
				assert.equal(await page.locator(`${BAR} .run .pill.field.pointed`).evaluate((el) => el.style.getPropertyValue('--pill')), '#ffa500');
				await keys.type('cups=2 ');
				await page.locator(`${BAR} .box[data-key="cups"]`).waitFor();
				assert.deepEqual(await page.evaluate(() => window.datum.bar.pills()), [], 'a word typed narrows the panes');
				assert.equal((await enter(app)).trim(), 'moment coffee cups=2');
				await until(app.entries, (es) => es.some((e) => e.field === 'coffee'));
				await line(page, []);
			});
		});

		test('the caret goes before, between and after pills, and Backspace or a press makes one text', async () => {
			await onCli(async (app, page, keys) => {
				await keys.type('change mood happy 25m ');
				await line(page, ['change ', '[mood]', '[happy]', '[25m]']);
				for (let i = 0; i < 3; i++) await keys.press('ArrowLeft');
				// Before them all: a word typed there is one of its own, and the space that ends it is not doubled.
				await keys.type('-y');
				await line(page, ['change -y ', '[mood]', '[happy]', '[25m]']);
				await keys.press('Space');
				await line(page, ['change ', '[-y]', '[mood]', '[happy]', '[25m]']);
				// Between two: Backspace makes the one before the caret text, still a word.
				await keys.press('ArrowRight');
				await keys.press('ArrowRight');
				await keys.press('Backspace');
				await line(page, ['change ', '[-y]', '[mood]', 'happy ', '[25m]']);
				for (let i = 0; i < 'happy'.length; i++) await keys.press('Backspace');
				await keys.type('sad');
				await keys.press('Space');
				await line(page, ['change ', '[-y]', '[mood]', '[sad]', '[25m]']);
				await page.locator(`${BAR} .run .pill.state`).click();
				await line(page, ['change ', '[-y]', '[mood]', 'sad ', '[25m]']);
				assert.equal((await enter(app)).trim(), 'change -y mood sad 25m');
			});
		});

		test('a key still being written keeps its frame, on its own text, beside the pills', async () => {
			await onCli(async (app, page, keys) => {
				await keys.type('moment tea');
				await page.locator(`${BAR} .key[data-key="amount"]`).waitFor();
				await keys.type(' 3');
				const frame = page.locator(`${BAR} .frame[data-key="amount"]`);
				await frame.waitFor();
				const off = await page.evaluate(() => {
					const box = document.querySelector('.prompt-bar input');
					const text = box.getBoundingClientRect().left + parseFloat(getComputedStyle(box).paddingLeft);
					// Past a touch screen's zero-width stand-in, which has no width.
					return Math.abs(document.querySelector('.prompt-bar .frame').getBoundingClientRect().left - text);
				});
				assert.ok(off < 1, `the frame is ${off}px off its text`);
				await keys.type(' ');
				await page.locator(`${BAR} .box[data-key="amount"]`).waitFor();
				assert.equal((await enter(app)).trim(), 'moment tea 3');
				await keys.type('moment tea 3 cups=');
				assert.equal(await page.locator(`${BAR} .frame[data-key="cups"] .default`).textContent(), '1');
				assert.equal((await enter(app)).trim(), 'moment tea 3', 'an empty key= comes off');
			});
		});

		test('the next line typed before the last has answered is drawn once: its pills sweep out with nothing', async () => {
			await onCli(async (app, page, keys) => {
				await page.evaluate(() => {
					window.swept = 0;
					new MutationObserver((all) => {
						for (const { addedNodes } of all) for (const el of addedNodes) if (el.classList?.contains('swept')) window.swept += 1;
					}).observe(document.body, { childList: true, subtree: true });
				});
				await keys.type('moment coffee');
				await keys.press('Enter');
				await keys.type('change mood happy ');
				await until(app.entries, (es) => es.some((e) => e.field === 'coffee'));
				await line(page, ['change ', '[mood]', '[happy]']);
				assert.equal(await page.evaluate(() => window.swept), 0);
			});
		});

		test('the checkbox’s words are clear of the corner’s button', async () => {
			await onCli(async (_, page) => {
				const hit = await page.locator('label:has([data-word-pills])').evaluate((label) => {
					const { left, right, top, bottom } = label.getBoundingClientRect();
					return [left + 4, (left + right) / 2, right - 8].every((x) => label.contains(document.elementFromPoint(x, (top + bottom) / 2)));
				});
				assert.ok(hit, 'something stands over it');
			});
		});

		test('either switch turns it off: the same line is plain text, runs the same, and a reload keeps it off', async () => {
			await onCli(async (app, page, keys) => {
				await page.locator('[data-word-pills]').uncheck();
				await page.locator(`${BAR} input`).focus();
				await keys.type('moment coffee cups=2 ');
				await line(page, ['moment coffee cups=2 ']);
				assert.equal(await page.locator(`${BAR} .run .pill`).count(), 0);
				assert.equal((await enter(app)).trim(), 'moment coffee cups=2');

				await app.reload();
				assert.equal(await page.locator('[data-word-pills]').isChecked(), false);
				await settingsDoor(page);
				await page.locator('[data-setting="word-pills"]').check();
				assert.equal(await page.evaluate(() => localStorage.getItem('datum.cli.wordPills.v1')), null);
			});
		});
	});
}
