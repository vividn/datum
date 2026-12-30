// The CLI widget's command palette (da_4il7f19w): every command the CLI's help lists, each opened to its flags,
// building the line in the bar as it goes.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ready, seedLines, sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, along, widgetPane } from './support/layout.mjs';

before(startApp);
after(stopApp);

const PAGE = JSON.stringify(along('column', widgetPane('repl', 'cli')));
const line = (page) => page.locator('.prompt-bar input').inputValue();
const rows = (page) => page.locator('.palette [role=option]');
const row = (page, label) => page.locator(`.palette [role=option][data-row="${label}"]`);
const at = (page, level) => page.locator(`.palette[data-palette=${level}]`).waitFor();
const back = (page) => page.locator('.palette button.back').click();
const typed = (page, said) => page.waitForFunction((said) => document.querySelector('.prompt-bar input').value === said, said);

/** The palette, open on its list; the line as plain text unless `pills`, since the box is read as the whole line. */
async function opened(app, pills = false) {
	await ready(app.page);
	await app.page.locator('[data-word-pills]').setChecked(pills);
	// The page is shared, and the test before may have left it open, at any level.
	while (await app.page.locator('.palette.open').count()) await back(app.page);
	await app.page.locator('.palette .opener').click();
	await at(app.page, 'list');
	await rows(app.page).first().waitFor();
}

/** `datum --help`'s own list: its headings, and each command under them with its summary. */
async function helped(app) {
	const { stdout } = await app.runLine('help');
	const lines = stdout.replace(/\x1b\[[\d;]*m/g, '').split('\n');
	return lines
		.slice(lines.indexOf('LOGGING:'), lines.indexOf('GLOBAL OPTIONS:'))
		.map((l) => /^ {2}(\S+) {2,}(\S.*)$/.exec(l)?.[1] ?? /^(\S.*):$/.exec(l)?.[1])
		.filter(Boolean);
}

for (const [size, options] of [['a phone, 390 px', PHONE], ['a desktop', DESKTOP]]) {
	const shared = sharedApp(options);
	const onCli = (fn) => shared.solo(fn, PAGE);

	describe(`the palette on ${size}`, () => {
		test("lists every command the CLI's help lists, under its headings", async () => {
			await onCli(async (app) => {
				const listed = await helped(app);
				assert.ok(listed.length > 40, `help lists ${listed.length}`);
				await opened(app);
				const drawn = await app.page
					.locator('.palette .rows')
					.evaluate((el) => [...el.children].map((c) => c.dataset.row ?? c.textContent));
				assert.deepEqual(drawn, listed);
				const wide = await app.page.evaluate(() => document.querySelector('.palette .rows').scrollWidth - document.querySelector('.palette .rows').clientWidth);
				assert.equal(wide, 0, 'the list scrolls sideways');
			});
		});

		test('a command and its flag go on the line, and Back goes up to the list a level at a time', async () => {
			await onCli(async (app) => {
				const { page } = app;
				await opened(app);
				await row(page, 'retime').click();
				await at(page, 'command');
				await typed(page, 'retime ');
				await row(page, 'flags').click();
				await at(page, 'flags');
				await row(page, '-r, --relative').click();
				await typed(page, 'retime -r ');
				// One with a value takes the caret to the line, and shows the value typed there.
				await row(page, '--offset DUR').click();
				await typed(page, 'retime -r --offset ');
				await page.keyboard.type('5m');
				await row(page, '--offset DUR').getByText('--offset 5m').waitFor();
				// A flag on the line comes off with its value.
				await row(page, '--offset DUR').click();
				await typed(page, 'retime -r ');
				await back(page);
				await at(page, 'command');
				await back(page);
				await at(page, 'list');
				assert.equal(await line(page), 'retime -r ', 'Back took words off the line');
				assert.ok(await row(page, 'moment').count());
			});
		});

		test('what can stand next is picked, beside words drawn as pills, and the line runs and closes the palette', async () => {
			await onCli(async (app) => {
				const { page } = app;
				await seedLines(app, ['change mood happy -y -t 10:00']);
				await opened(app, true);
				await row(page, 'change').click();
				await row(page, 'mood').click();
				await row(page, 'happy').click();
				await page.locator('.prompt-bar .typed', { hasText: 'happy' }).waitFor();
				await row(page, 'flags').click();
				const time = page.locator('.palette [role=option][data-row^="-t, --time"]');
				await time.click();
				await page.keyboard.type('10:30');
				await time.getByText('--time 10:30').waitFor();
				await page.locator('.prompt-bar button.send').click();
				await page.locator('.palette .opener').waitFor();
				const { rows } = JSON.parse((await app.runLine('tail mood --json')).stdout);
				assert.equal(rows.length, 2);
				assert.equal(await line(page), '');
			});
		});
	});
}

describe('on a desktop, by the keyboard', () => {
	const shared = sharedApp(DESKTOP);

	test('Ctrl+K opens it, typing filters by name, alias or summary, and the keys go in and back', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await ready(page);
			await page.locator('[data-word-pills]').uncheck();
			await page.keyboard.press('Control+k');
			await at(page, 'list');
			await page.keyboard.type('timeline');
			await page.waitForFunction(() => document.querySelectorAll('.palette [role=option]').length < 5);
			assert.ok(await row(page, 'dayview').count(), 'a word of its summary did not find dayview');
			await page.locator('.palette input').fill('rt');
			assert.equal(await rows(page).first().getAttribute('data-row'), 'retime', 'its alias did not lead');
			await page.keyboard.press('Enter');
			await typed(page, 'retime ');
			await page.keyboard.press('Enter');
			await at(page, 'flags');
			await page.keyboard.press('ArrowDown');
			assert.equal(await page.locator('.palette [aria-selected=true]').getAttribute('data-row'), await rows(page).nth(1).getAttribute('data-row'));
			await page.keyboard.press('Escape');
			await at(page, 'command');
			await page.keyboard.press('Backspace');
			await at(page, 'list');
			await page.keyboard.press('Escape');
			await page.locator('.palette .opener').waitFor();
			assert.equal(await line(page), 'retime ', 'closing it took the line');
		}, PAGE);
	});

	test('Ctrl+K opens one palette where there are two CLI widgets', async () => {
		await shared.solo(async ({ page }) => {
			await ready(page);
			assert.equal(await page.locator('.palette').count(), 2);
			await page.keyboard.press('Control+k');
			await at(page, 'list');
			assert.equal(await page.locator('.palette.open').count(), 1);
		}, JSON.stringify(along('column', widgetPane('one', 'cli'), widgetPane('two', 'cli'))));
	});

	test('a line edited by hand is what it shows, and a subcommand opens to its own flags', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await opened(app);
			await row(page, 'db').click();
			await row(page, 'backup').click();
			await typed(page, 'db backup ');
			await row(page, 'flags').click();
			assert.ok(await row(page, '--overwrite').count());
			await page.locator('.prompt-bar input').fill('db purge ');
			await row(page, '--rejoin').waitFor();
		}, PAGE);
	});
});

test("in the CLI's own tab, the tab's ‹ Back gives way to the palette's while it is open", async () => {
	await withApp(async (app) => {
		const { page } = app;
		await page.goto(new URL('/cli', page.url()).href);
		await ready(page);
		const away = page.locator('button.back', { hasText: 'Back' });
		await away.waitFor();
		await opened(app);
		assert.equal(await away.count(), 0);
		await back(page);
		await away.waitFor();
	}, PHONE);
});
