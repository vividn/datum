// A tab's fixed command (da-339ec). vividn, 2026-11-09: «while on the setup
// screen, there should be a special pill that appears, non dismissable at the
// very begining of the input "setup", similarly for some other tabs».
//
// So on the sync tab the line runs as `sync <typed>` and the pill outlives
// Backspace and the clear; a tab with no command is the line it was. (The
// setup tab was the first; it went into the fields widget, da_zv4oi7r4.) Its
// output is the app's, open or closed as on every tab (da-qu9j8, which undid
// the 11-09 «keep the CLI output closed by default on this tab»).

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, rested } from './support/layout.mjs';
import { unfold } from './support/bar.mjs';

before(startApp);
after(stopApp);

const BAR = '.prompt-bar';

test('the sync tab: `sync` is a pill no key takes, a line runs after it, and its output stays as it was', async () => {
	await withApp(async (app) => {
		const { page } = app;
		const pill = page.locator(`${BAR} .fixed`);
		const output = page.locator(`${BAR} .section.output`);
		const box = page.locator(`${BAR} input`);

		await app.toCollect();
		await unfold(page);
		assert.equal(await pill.count(), 0, 'collect has no command');

		await page.evaluate(() => window.datum.shell.open('sync'));
		await pill.waitFor();
		assert.equal((await pill.innerText()).trim(), 'sync');
		assert.equal(await output.count(), 1, 'arriving on sync closed the output');

		await box.fill('status');
		await box.press('Enter');
		await page.waitForFunction(() => window.datum.bar.last()?.line === 'sync status');
		assert.equal(await page.evaluate(() => window.datum.bar.last().result.code), 0);
		assert.equal(await output.count(), 1, 'the run closed the output on this tab');
		// A line that says the command already (the sync widget's `sync status ` prefill) is not said twice.
		await box.fill('sync status --json');
		await box.press('Enter');
		await page.waitForFunction(() => window.datum.bar.last()?.line !== 'sync status');
		assert.equal(await page.evaluate(() => window.datum.bar.last().line), 'sync status --json', 'a line that says the command was prefixed again');

		// Backspace in an empty box, and the clear, leave it.
		await box.focus();
		await box.press('Backspace');
		await box.fill('tea');
		await page.locator(`${BAR} button.prompt.clears`).click();
		assert.equal(await box.inputValue(), '');
		assert.equal((await pill.innerText()).trim(), 'sync');
		// The history's line comes back without the command, so it is not said twice.
		await box.press('ArrowUp');
		assert.equal(await box.inputValue(), 'status --json');

		// Back on collect: no pill, the output as it was, and a line as typed.
		await app.toCollect();
		assert.equal(await output.count(), 1);
		assert.equal(await pill.count(), 0);
		await box.fill('moment tea');
		await box.press('Enter');
		await page.waitForFunction(() => window.datum.bar.last()?.line === 'moment tea');
	}, DESKTOP);
});

// The › list there (da-zx826). vividn, 2026-11-09: «show setups own options or
// other pages you can go to. like db and sync and stuff could still be on there
// because they switch to their respective tabs». So a tab's list is its own
// command's, and never lists the tab itself.
test("the › list on a tab with a command is that command's, and never lists the tab itself", async () => {
	await withApp(async (app) => {
		const { page } = app;
		const commands = (open) => page.evaluate((o) => window.datum.bar.commands(o), open);
		const list = page.locator(`${BAR} #bar-commands`);
		const shown = () =>
			list.locator('button[data-command], button[data-flag], button[data-menu]').evaluateAll((bs) => bs.map((b) => b.dataset.command ?? (b.dataset.flag && `flag ${b.dataset.flag}`) ?? `menu ${b.dataset.menu}`));
		const open = async () => {
			await commands(true);
			await list.locator('[data-command="undo"]').waitFor();
		};

		await app.toCollect();
		await open();
		const base = await shown();
		assert.ok(base.includes('menu write') && base.includes('db'), `collect's list is the base row: ${base}`);
		await commands(false);
		await list.waitFor({ state: 'detached' });
		await page.evaluate(() => window.datum.shell.open('sync'));
		await page.waitForFunction(() => document.querySelector('.prompt-bar .fixed')?.textContent.trim() === 'sync');
		await open();
		const sync = await shown();
		assert.ok(!sync.includes('sync'), `the sync tab does not list itself: ${sync}`);
		assert.ok(sync.some((c) => c.startsWith('sync ')), `sync's own subcommands are listed: ${sync}`);
	}, PHONE);
});

// A plain mouse (da-l4cjg): its wheel turns only vertically, and a held
// command's flags run far past the screen's right edge. So a wheel whose
// turn is down scrolls the one row sideways, as a trackpad's swipe does, and
// leaves a row that fits alone. Setup's list was the long one until its flags
// left it (da-weass); a held `moment`'s flags are the long list now.
test('on a desktop, a vertical wheel over the › list scrolls a long one sideways and leaves one that fits', async () => {
	await withApp(async (app) => {
		const { page } = app;
		const commands = (open) => page.evaluate((o) => window.datum.bar.commands(o), open);
		const list = page.locator(`${BAR} #bar-commands`);
		// Up and done sliding: a wheel sent while it slides never reaches the page. Read by
		// where it stands, its clip's top, as the slide's animation may not have begun yet and a list
		// still below, its rise not started, is a still box too (da-rhk57).
		const open = async () => {
			await commands(true);
			await list.locator('[data-command="undo"]').waitFor();
			await page.waitForFunction(() => {
				const el = document.querySelector('.prompt-bar #bar-commands');
				return Math.abs(el.getBoundingClientRect().top - el.parentElement.getBoundingClientRect().top) < 0.5;
			});
			await rested(page, list);
		};
		const where = () =>
			list.evaluate((el) => {
				const row = el.querySelector('.bar.commands');
				return { scrolled: row.scrollLeft, room: row.scrollWidth - row.clientWidth, last: [...row.querySelectorAll('button')].at(-1).getBoundingClientRect().x };
			});
		// Wheels over the list, down unless told, each one heard there before it is read, so a wheel lost on the way is not one that moved nothing.
		const turn = async (steps, dx = 0, dy = 400) => {
			await list.evaluate((el) => {
				window.wheels = 0;
				el.heard ??= el.addEventListener('wheel', () => (window.wheels += 1)) ?? true;
			});
			const box = await list.boundingBox();
			await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
			for (let i = 0; i < steps; i++) await page.mouse.wheel(dx, dy);
			await page.waitForFunction((n) => window.wheels === n, steps);
		};

		await app.toCollect();
		await open();
		const short = await where();
		assert.equal(short.room, 0, `collect's list overflows by ${short.room}px: the case that fits is not tested`);
		await turn(2);
		assert.deepEqual(await where(), short, 'a wheel moved a list that fits');
		await commands(false);
		await list.waitFor({ state: 'detached' });

		// Held, `moment` fills the line and its flags take the row (da-st2xl): lifted once they are drawn.
		await open();
		await list.locator('[data-menu="write"]').click();
		const moment = list.locator('[data-command="moment"]');
		await moment.waitFor();
		await rested(page, list);
		const at = await moment.boundingBox();
		await page.mouse.move(at.x + at.width / 2, at.y + at.height / 2);
		await page.mouse.down();
		await list.locator('[data-flag]').first().waitFor();
		await page.mouse.up();
		await rested(page, list);
		const before = await where();
		const width = page.viewportSize().width;
		assert.ok(before.room >= 800, `moment's flags overflow by ${before.room}px of a ${width}px screen: the long case is not tested`);
		await turn(1);
		const after = await where();
		assert.ok(after.last <= before.last - 300, `a wheel down took the last flag from ${before.last}px to ${after.last}px, the row ${after.scrolled}px of ${before.room}px along`);
		// A sideways wheel (a trackpad's swipe) is the browser's own scroll still: turning it too would take it and move nothing.
		await turn(1, 400, 0);
		await page.waitForFunction((x) => [...document.querySelectorAll('.prompt-bar #bar-commands .bar.commands button')].at(-1).getBoundingClientRect().x <= x - 300, after.last).catch(() => {});
		const across = await where();
		assert.ok(across.last <= after.last - 300, `a sideways wheel took the last flag from ${after.last}px to ${across.last}px, the row ${across.scrolled}px of ${before.room}px along`);
		assert.ok(await list.locator('[data-flag]').count(), 'the wheel left the flags');
	}, DESKTOP);
});
