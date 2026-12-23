// The `❯` as a button (da-xw655): it turns a quarter and inverts while the
// output is open, and a press opens the output or shuts it (da_zyy0ghv5,
// vividn, 2026-12-21: «Right now it opens the vestigial of the command
// palette, but that is rather confusing now. Let's instead have it open/close
// the output bar»). No command widget opens over the output any more
// (da_l7mntrg4).

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp } from './support/app.mjs';
import { unfold } from './support/bar.mjs';
import { rested, withBar } from './support/layout.mjs';

before(startApp);
after(stopApp);

const BAR = '.prompt-bar';
const CHEVRON = `${BAR} button.prompt`;

const shared = sharedApp({ viewport: { width: 1280, height: 800 }, prepare: withBar });
const onPage = async (fn) => {
	const app = await shared();
	await app.page.locator(`${BAR} input`).fill('');
	await app.home();
	await app.empty();
	await unfold(app.page);
	return fn(app);
};

/** What the button says to assistive tech, and how it is drawn, once its turn and fill have settled. */
const chevron = (page) =>
	page.locator(CHEVRON).evaluate(async (el) => {
		await Promise.all(el.getAnimations().map((a) => a.finished));
		const style = getComputedStyle(el);
		const accent = getComputedStyle(document.documentElement).getPropertyValue('--accent').trim();
		const probe = document.createElement('i');
		// Mixed as the fill is: the same color, spelled the same.
		probe.style.color = `color-mix(in srgb, ${accent} 100%, transparent)`;
		document.body.append(probe);
		const accentRgb = getComputedStyle(probe).color;
		probe.remove();
		return {
			label: el.getAttribute('aria-label'),
			expanded: el.getAttribute('aria-expanded'),
			controls: el.getAttribute('aria-controls'),
			transform: style.transform,
			filled: style.backgroundColor === accentRgb,
			radius: style.borderRadius,
			size: el.getBoundingClientRect().height
		};
	});

describe('the ❯ opens and shuts the output', () => {
	/** Whether the output is open, by the tab's word, and whether any command or dialog is drawn. */
	const seen = (page) =>
		page.evaluate(() => ({
			output: !!document.querySelector('.prompt-bar button.prompt[aria-expanded="true"]'),
			palette: !!document.querySelector('.prompt-bar [data-command]') || !!document.querySelector('dialog[open]')
		}));
	const until = async (page, output) => {
		await page.locator(`${BAR} button.prompt[aria-expanded="${output}"]`).waitFor();
		await rested(page, page.locator(BAR));
		return seen(page);
	};

	test('a press shuts the open output, unturned and unfilled, a second opens it, turned and filled, and no palette comes either time', async () => {
		await onPage(async ({ page, errors }) => {
			const open = await chevron(page);
			assert.deepEqual([open.label, open.expanded, open.controls, open.filled], ['close the output', 'true', 'bar-output', true]);
			// A quarter turn back, so the ❯ points up: matrix(cos −90°, sin −90°, −sin −90°, cos −90°, 0, 0).
			const [a, b, c, d] = open.transform.match(/-?[\d.e-]+/g).map(Number);
			assert.deepEqual([a, b, c, d].map((n) => Math.round(n)), [0, -1, 1, 0], `the open ❯ points up: ${open.transform}`);
			assert.equal(open.radius, '50%');
			assert.ok(open.size >= 24, `the ❯ is ${open.size}px`);

			await page.locator(CHEVRON).click();
			assert.deepEqual(await until(page, false), { output: false, palette: false });
			const shut = await chevron(page);
			assert.deepEqual([shut.label, shut.expanded, shut.filled, shut.transform], ['open the output', 'false', false, 'none']);

			await page.locator(CHEVRON).click();
			assert.deepEqual(await until(page, true), { output: true, palette: false });
			assert.equal((await chevron(page)).expanded, 'true');
			assert.notEqual(await page.evaluate(() => document.activeElement?.tagName), 'INPUT', 'the ❯ took the caret');
			assert.deepEqual(errors, []);
		});
	});

	test('the keyboard: Enter and Space press it', async () => {
		await onPage(async ({ page, errors }) => {
			await page.locator(CHEVRON).focus();
			await page.keyboard.press('Enter');
			assert.deepEqual(await until(page, false), { output: false, palette: false });
			await page.keyboard.press('Space');
			assert.deepEqual(await until(page, true), { output: true, palette: false });
			assert.deepEqual(errors, []);
		});
	});
});

// vividn, 2026-12-23: «when you click on an entry in the output section it still
// opens the vestigial command palette. Get rid of this behavior» (da_l7mntrg4).
test('a tap on an entry in the output selects it and opens no palette', async () => {
	await onPage(async ({ page, errors }) => {
		await page.locator(`${BAR} input`).fill('moment coffee');
		await page.locator(`${BAR} input`).press('Enter');
		await page.locator(`${BAR} .section.output .group:first-child .doc[data-hid]`).first().click({ position: { x: 4, y: 4 } });
		await page.waitForFunction(() => window.datum.bar.pills().some((p) => p.kind === 'hid'));
		// One that opened would do so frames later: wait out whatever moves.
		await rested(page, page.locator(BAR));
		assert.equal(await page.locator(`${BAR} [data-command]`).count(), 0, 'the tap opened commands over the output');
		assert.deepEqual(errors, []);
	});
});

// vividn, 2026-11-07 (da-gf5xx): «I want the ^ to then unfold into an x,
// same weight and style as the chevron. clicking it then clears any input
// text and pills. Similarly when you start typing text into the input bar
// without the command window open, the > should unfold into an x
// (horizontally this time and keeping its dark background) and then also
// clear the input when clicked. Then we can remove the clearing x on the
// right side». The chevron is the ×'s two strokes, each dashed to its first
// half; the × runs them their whole length (8√2, 11.32).
describe('with input on the line, the ❯ is the ×', () => {
	const BOX = `${BAR} input`;
	const NOTE = { id: 'c', kind: 'note', text: '-c two' };

	/** The button once it has come to rest: what it says, how it is drawn, how much of each stroke shows, and where the focus is. */
	const face = (page) =>
		page.locator(CHEVRON).evaluate(async (el) => {
			for (let moving = el.getAnimations({ subtree: true }); moving.length; moving = el.getAnimations({ subtree: true }))
				await Promise.all(moving.map((a) => a.finished));
			const style = getComputedStyle(el);
			const [a, b] = style.transform === 'none' ? [1, 0] : style.transform.match(/-?[\d.e-]+/g).map(Number);
			return {
				label: el.getAttribute('aria-label'),
				title: el.getAttribute('title'),
				act: el.dataset.act ?? null,
				expanded: el.getAttribute('aria-expanded'),
				up: Math.round(a) === 0 && Math.round(b) === -1,
				filled: style.backgroundColor !== 'rgba(0, 0, 0, 0)',
				strokes: [...el.querySelectorAll('path')].map((p) => parseFloat(getComputedStyle(p).strokeDasharray)),
				focus: document.activeElement?.tagName
			};
		});
	// The output open, as `onPage` leaves it.
	const CHEVRON_FACE = { label: 'close the output', title: 'close the output', act: null, strokes: [5.66, 5.66] };
	const CROSS = { label: 'clear the input', title: 'clear the input', act: 'fill', strokes: [11.32, 11.32] };
	const line = (page) => page.evaluate(() => ({ text: document.querySelector('.prompt-bar input').value, pills: window.datum.bar.pills().length }));
	const pick = (f, keys) => Object.fromEntries(keys.map((k) => [k, f[k]]));
	const KEYS = ['label', 'title', 'act', 'strokes'];

	test('the output open: text unfolds the ^, filled, and a tap clears the text and a pill, the focus staying in the box', async () => {
		await onPage(async ({ page, errors }) => {
			await page.locator(BOX).focus();
			await page.evaluate((pill) => window.datum.bar.setPills([pill]), NOTE);
			await page.locator(BOX).fill('occur tea');
			const cross = await face(page);
			assert.deepEqual(pick(cross, KEYS), CROSS);
			assert.deepEqual([cross.up, cross.filled, cross.expanded], [true, true, 'true'], 'the × is not on the turned, filled button');
			await page.locator(CHEVRON).click();
			assert.deepEqual(await line(page), { text: '', pills: 0 });
			const after = await face(page);
			assert.deepEqual(pick(after, KEYS), CHEVRON_FACE);
			assert.deepEqual([after.up, after.filled, after.expanded], [true, true, 'true'], 'the output went with the text');
			assert.equal(after.focus, 'INPUT', 'the × took the focus from the box');
			assert.deepEqual(errors, []);
		});
	});

	test('the output shut with text typed: the ❯ unfolds on its own ground, and a tap clears the line, the focus staying in the box', async () => {
		await onPage(async ({ page, errors }) => {
			await page.locator(CHEVRON).click();
			await page.locator(`${BAR} button.prompt[aria-expanded="false"]`).waitFor();
			await rested(page, page.locator(BAR));
			await page.locator(BOX).fill('occur tea');
			const cross = await face(page);
			assert.deepEqual(pick(cross, KEYS), CROSS);
			assert.deepEqual([cross.up, cross.filled, cross.expanded], [false, false, 'false'], 'the closed × turned or filled');
			assert.equal(await page.locator(`${BAR} .clear`).count(), 0, 'the × on the right is still drawn');
			await page.locator(CHEVRON).click();
			assert.deepEqual(await line(page), { text: '', pills: 0 });
			const after = await face(page);
			assert.deepEqual(pick(after, KEYS), { ...CHEVRON_FACE, label: 'open the output', title: 'open the output' });
			assert.equal(after.focus, 'INPUT', 'the × took the focus from the box');
			assert.equal(await page.locator(`${BAR} button.prompt[aria-expanded="true"]`).count(), 0, 'the × opened the output');
			assert.deepEqual(errors, []);
		});
	});

	// A pill alone: the ❯, which shuts the output and keeps the pill.
	test('a pill alone: it is the ❯, and a tap shuts the output, the pill kept', async () => {
		await onPage(async ({ page, errors }) => {
			await page.evaluate((pill) => window.datum.bar.setPills([pill]), NOTE);
			assert.deepEqual(pick(await face(page), KEYS), CHEVRON_FACE);
			await page.locator(CHEVRON).click();
			await page.locator(`${BAR} button.prompt[aria-expanded="false"]`).waitFor();
			assert.equal(await page.evaluate(() => window.datum.bar.pills().length), 1, 'the ❯ cleared the pill');
			await page.evaluate(() => window.datum.bar.setPills([]));
			assert.deepEqual(errors, []);
		});
	});

	test('the strokes unfold after the turn, and with no motion asked for they swap at once', async () => {
		await onPage(async ({ page, errors }) => {
			const timing = () =>
				page.locator(`${CHEVRON} path`).first().evaluate((p) => {
					const style = getComputedStyle(p);
					return [style.transitionDuration, style.transitionDelay];
				});
			await page.locator(BOX).fill('occur');
			await page.locator(`${CHEVRON}.clears`).waitFor();
			assert.deepEqual(await timing(), ['0.16s', '0.16s'], 'the × does not wait for the turn');
			await page.emulateMedia({ reducedMotion: 'reduce' });
			try {
				assert.equal((await timing())[0], '0s');
				assert.equal(await page.locator(CHEVRON).evaluate((el) => getComputedStyle(el).transitionDuration), '0s', 'the turn animates');
			} finally {
				await page.emulateMedia({ reducedMotion: null });
			}
			assert.deepEqual(errors, []);
		});
	});
});
