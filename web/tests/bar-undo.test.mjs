// The bar's undo (da_l19cs81q): right after the last command's answer in the strip under a phone's input, while that shows and
// the command wrote, it is that command's ↶ (da_wf1dkjjt).
//
// vividn, 2026-12-23: «remove the undo button on the right side of the input bar when the output section is open. That
// was a misunderstanding of what I wanted the other day and should be superseded by the new undo button appearing on the
// rough patch», «show the undo right to the right of that little render line, keep it close for smaller commands», and of
// the line: «It's just when it fades no tab is left».

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { DESKTOP, rested, withBarShut } from './support/layout.mjs';
import { unfold } from './support/bar.mjs';

before(startApp);
after(stopApp);

// A layout with a CLI widget beside the dashboard, so the bar has an output section.
const PHONE = { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true }, prepare: withBarShut };
const shared = sharedApp(PHONE);
const onPhone = async (fn) => {
	const app = await shared();
	await app.home();
	await app.empty();
	return fn(app);
};

const PATCH = '.last-strip';
const UNDO = `${PATCH} button.bar-undo`;
const LAST = `${PATCH} .reopen`;
const rows = async (app, field) => JSON.parse((await app.run(['tail', field, '--json'])).stdout).rows;

describe('the undo in the strip under the input', () => {
	test('stands right after the last command’s line, takes it back, and is gone', async () => {
		await onPhone(async (app) => {
			const { page } = app;
			await app.submit('occur barundo -y -t 10:00');
			await page.locator(UNDO).waitFor();
			assert.equal((await page.locator(UNDO).innerText()).trim(), 'undo');
			assert.equal(await page.locator(`${UNDO} svg`).count(), 1, 'no icon');
			await rested(page, page.locator(UNDO));
			const [patch, last, undo] = await Promise.all([PATCH, LAST, UNDO].map((s) => page.locator(s).boundingBox()));
			assert.ok(undo.x >= last.x + last.width && undo.x - last.x - last.width < 10, `the command is ${JSON.stringify(last)}, the undo ${JSON.stringify(undo)}`);
			// At the strip's right end (da_s9g93cv5).
			const room = patch.x + patch.width - undo.x - undo.width;
			assert.ok(room >= 0 && room < 12, `the undo ends ${room}px from the right`);
			assert.ok(undo.y >= patch.y - 0.5 && undo.y + undo.height <= patch.y + patch.height + 0.5, 'the undo is out of the strip');

			await page.locator(UNDO).tap();
			await page.locator(UNDO).waitFor({ state: 'detached' });
			await app.idle();
			assert.equal((await rows(app, 'barundo')).length, 0, 'the undo left the entry');
		});
	});

	// da_su5inevc, vividn, 2026-12-24: «Let's turn that bar the slightly lighter shade like we use for the output bar».
	test('fades with the last command, and the strip is then empty, plain and in the output’s shade throughout', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await page.clock.runFor(200);
			await app.idle();
			assert.equal((await page.locator(PATCH).innerText()).trim(), '', 'words with nothing logged');
			const ground = (selector) => page.locator(selector).evaluate((el) => {
				const { backgroundColor, backgroundImage } = getComputedStyle(el);
				return { backgroundColor, backgroundImage };
			});
			const empty = await ground(PATCH);
			await app.submit('occur barfade -y -t 10:00');
			await page.locator(UNDO).waitFor();
			assert.deepEqual(await ground(LAST), empty, 'the last command is on another shade');
			await app.clock.forward(16_000);
			await page.locator(UNDO).waitFor({ state: 'detached' });
			assert.equal(await page.getByRole('button', { name: 'show the output' }).count(), 0, 'a tab is left');
			assert.equal((await page.locator(PATCH).innerText()).trim(), '');
			await unfold(page);
			assert.deepEqual(empty, await ground('.prompt-bar .section.output'));
			assert.equal(empty.backgroundImage, 'none');
		}, { ...PHONE, clock: todayAt(12, 0), holdTimers: true });
	});

	test('stands for no command that only read, nor one that failed', async () => {
		await onPhone(async (app) => {
			const { page } = app;
			await app.submit('occur barread -y -t 11:00');
			await page.locator(UNDO).waitFor();
			await app.submit('tail');
			await page.locator(UNDO).waitFor({ state: 'detached' });
			await app.submit('occur barread --nonsense');
			await page.locator(`${LAST}.failed`).waitFor();
			assert.equal(await page.locator(UNDO).count(), 0, 'an undo after an error');
		});
	});

	// A refused undo says why where a touch screen sees it, not in a title alone: a notice over the bar (da_sp2xvnjm).
	test('a press on a refused undo says so over the bar', async () => {
		await onPhone(async (app) => {
			const { page } = app;
			await app.submit('occur barrefused -y -t 12:00 cups=2');
			const [{ hid }] = await rows(app, 'barrefused');
			await app.run(['update', hid, 'cups=3']);
			await page.locator(UNDO).tap();
			const told = page.locator('.prompt-bar .undo-refused');
			await told.waitFor();
			assert.equal(await told.innerText(), 'cannot undo: changed elsewhere');
			assert.equal(await page.locator(UNDO).getAttribute('aria-disabled'), 'true');
			await told.waitFor({ state: 'detached' });
		});
	});
});

for (const [name, screen] of [['a phone', PHONE], ['a wide screen', { ...DESKTOP, prepare: withBarShut }]])
	test(`on ${name} the input bar has no undo, the output open`, async () => {
		await withApp(async (app) => {
			const { page } = app;
			await app.submit('occur barnone -y -t 10:00');
			await unfold(page);
			await page.locator('.prompt-bar .group .frame').first().waitFor();
			assert.equal(await page.locator('.prompt-bar .section.input button', { hasText: 'undo' }).count(), 0);
			assert.equal(await page.locator('.bar-undo').filter({ visible: true }).count(), 0);
		}, screen);
	});
