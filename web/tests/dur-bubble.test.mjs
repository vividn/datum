// The dur bubble, right of the clock (da_soo21fn6), is the length pill and `-m`. vividn, 2026-12-22: «if no field is
// selected, then it should say dur, and tapping it switches to moment … widgets that show fields should filter to those
// that can take dur or are MOMENT kind respectively». On a phone, by touch.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { lengthAxis, spot } from '../src/lib/ticks.ts';
import { HELD_AT, ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { applyButton, enterLayoutMode, modifyBar } from './support/layout.mjs';
import { finger } from './support/press.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const PHONE = { viewport: { width: 375, height: 812 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT, clock: HELD_AT };
const DUR = '.time-row [data-dur-bubble]';
const HOLD = 700;

const KINDS = { coffee: 'moment', nap: 'on/off', room: 'change', person: 'record' };
const withFields = (fn, options = PHONE) =>
	withApp(async (app) => {
		for (const [field, kind] of Object.entries(KINDS)) assert.equal((await app.run(['setup', field, '--kind', kind])).code, 0);
		await app.redraw();
		await until(() => shown(app.page), (seen) => seen.length === 4);
		await fn(app);
	}, options);

/** Collect's field buttons. */
const shown = (page) => page.locator('.bar [data-field]').evaluateAll((all) => [...new Set(all.map((b) => b.dataset.field))].sort());
const pills = (page) => page.evaluate(() => window.datum.bar.pills().map((p) => `${p.text}${p.locked ? ' locked' : ''}`));
const setField = (page, field) =>
	page.evaluate((text) => window.datum.bar.setPills(text ? [{ id: 'field', kind: 'field', text }] : []), field);
/** What the bubble says: its words, or its arrow, and whether it is a pill. */
const face = (page) =>
	page.locator(DUR).evaluate((b) => {
		const arrow = b.querySelector('.length-arrow');
		return `${arrow ? (arrow.classList.contains('ahead') ? '→' : '←') : ''}${b.querySelector('.said').textContent.trim()}${b.classList.contains('set') ? ' set' : ''}`;
	});
const says = (page, want) => until(() => face(page), (seen) => seen === want);
const middle = async (page) => {
	const r = await page.locator(DUR).boundingBox();
	return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
};
const tap = async (page) => finger(page, await middle(page));
/** Dragged to notch `n` of its axis, left under none. */
const drag = async (page, n) => {
	const from = await middle(page);
	await finger(page, from, { x: from.x + spot(lengthAxis(from.x, page.viewportSize().width), n), y: from.y });
};

test('with no field: dur, a tap MOMENT, a drag a length either way, a tap takes either off, and the line draws neither', () =>
	withFields(async ({ page }) => {
		assert.equal(await face(page), 'dur');
		await tap(page);
		await says(page, 'MOMENT set');
		assert.deepEqual(await pills(page), ['-m']);
		assert.equal(await page.locator('.prompt-bar .pill').count(), 0);
		await tap(page);
		await says(page, 'dur');
		assert.deepEqual(await pills(page), []);

		await drag(page, -10);
		await says(page, '←10m set');
		assert.deepEqual(await pills(page), ['10m']);
		assert.equal(await page.locator('.prompt-bar .pill').count(), 0);
		// On from where it stands, one axis through none.
		await drag(page, -20);
		await says(page, '←30m set');
		await drag(page, -2);
		await says(page, '←40m set');
		await tap(page);
		await drag(page, -10);
		await says(page, '←10m set');
		await drag(page, 10);
		await says(page, 'dur');
		await drag(page, 10);
		await says(page, '→+10m set');
		await tap(page);
		await says(page, 'dur');

		// Over a moment, a drag is a length in its place.
		await tap(page);
		await drag(page, -10);
		await says(page, '←10m set');
		assert.deepEqual(await pills(page), ['10m']);
	}));

for (const field of ['nap', 'room'])
	test(`a ${KINDS[field]} field: →, a tap MOMENT, a drag a length, and a tap back to →`, () =>
		withFields(async ({ page }) => {
			await setField(page, field);
			await says(page, '→');
			await tap(page);
			await says(page, 'MOMENT set');
			assert.deepEqual(await pills(page), [field, '-m']);
			await tap(page);
			await says(page, '→');
			await drag(page, -10);
			await says(page, '←10m set');
			assert.deepEqual(await pills(page), [field, '10m']);
			await tap(page);
			await says(page, '→');
		}));

test('a MOMENT field: MOMENT, plain, and a tap or a drag does nothing; a length set before it can still be taken off', () =>
	withFields(async ({ page }) => {
		await setField(page, 'coffee');
		await says(page, 'MOMENT');
		await tap(page);
		await drag(page, -10);
		assert.equal(await face(page), 'MOMENT');
		assert.deepEqual(await pills(page), ['coffee']);

		await setField(page, null);
		await says(page, 'dur');
		await drag(page, -10);
		await says(page, '←10m set');
		await page.evaluate(() => window.datum.bar.setPills([...window.datum.bar.pills(), { id: 'field', kind: 'field', text: 'coffee' }]));
		await until(() => pills(page), (seen) => seen.length === 2);
		assert.equal(await face(page), '←10m set');
		await tap(page);
		await says(page, 'MOMENT');
	}));

test('a hold locks it and a run keeps it; a tap unlocks it', () =>
	withFields(async (app) => {
		const { page } = app;
		await drag(page, -10);
		await says(page, '←10m set');
		const at = await middle(page);
		const cdp = await page.context().newCDPSession(page);
		await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [at] });
		await page.waitForTimeout(HOLD);
		await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
		await page.locator(`${DUR}.locked .lock`).waitFor();

		await page.locator('.prompt-bar input').fill('on nap');
		await page.locator('.prompt-bar input').press('Enter');
		await until(() => page.evaluate(() => window.datum.bar.last()?.line), (line) => line?.startsWith('on nap'));
		await app.idle();
		assert.equal((await app.entries()).find((e) => e.field === 'nap').dur, 'PT10M');
		assert.deepEqual(await pills(page), ['10m locked']);
		await tap(page);
		await page.locator(`${DUR}.set:not(.locked)`).waitFor();
	}));

const listed = (page) => page.locator('.entries [data-field]').evaluateAll((all) => all.map((b) => b.dataset.field).filter((f) => f !== 'timezone').sort());
for (const [widget, home, seen] of [
	['Collect', 'collect', shown],
	['the fields list', 'fieldlist', listed]
])
	test(`${widget} shows the fields that take what is set, and all of them once it is taken off`, () =>
		withFields(async ({ page }) => {
			const shows = (want) => until(() => seen(page), (got) => got.join() === want);
			if (home !== 'collect') {
				// Fields hides the control panel, so a length set on Collect hides no field there, until its «Input bar» is on.
				await drag(page, -10);
				await says(page, '←10m set');
				await page.locator(`.root-bar [data-layout="${home}"]`).click();
				await page.locator(DUR).waitFor({ state: 'hidden' });
				await shows('coffee,nap,person,room');
				await enterLayoutMode(page);
				await modifyBar(page).getByRole('button', { name: 'layout settings' }).click();
				await page.getByRole('menuitemcheckbox', { name: 'Input bar', exact: true }).click();
				await page.keyboard.press('Escape');
				await applyButton(page).click();
				await page.locator('.frame[data-layout-mode]').waitFor({ state: 'detached' });
				await shows('nap,room');
				await tap(page);
			}
			await shows('coffee,nap,person,room');
			await drag(page, -10);
			await shows('nap,room');
			await tap(page);
			await shows('coffee,nap,person,room');
			await tap(page);
			await shows('coffee');
			await tap(page);
			await shows('coffee,nap,person,room');
		}));

test('it is touched 44px tall', () =>
	withFields(async ({ page }) => {
		const { x, y } = await middle(page);
		const { width } = await page.locator(DUR).boundingBox();
		const touched = await page.evaluate(
			(spots) => spots.map(([x, y]) => !!document.elementFromPoint(x, y)?.closest('[data-dur-bubble]')),
			[[x, y - 21], [x, y + 21], [x - width / 2 - 3, y], [x + width / 2 + 3, y]]
		);
		assert.deepEqual(touched, [true, true, true, true]);
	}));

test('on a wide screen it stands beside the clock, and the prompt keeps its place whatever it says', () =>
	withFields(async ({ page }) => {
		const bubble = page.locator('.prompt-bar [data-dur-bubble]');
		const left = () => page.locator('.prompt-bar input').evaluate((el) => el.getBoundingClientRect().left);
		const before = await left();
		await bubble.click();
		await page.locator('.prompt-bar [data-dur-bubble].set').waitFor();
		assert.equal(await left(), before);
		assert.deepEqual(await pills(page), ['-m']);
		await bubble.click();
		await until(() => pills(page), (seen) => seen.length === 0);
	}, { viewport: { width: 1280, height: 800 }, home: ON_COLLECT, clock: HELD_AT }));

const SEVEN = { names: ['collect', 'welcome', 'fieldlist', 'analyze', 'sync', 'dayview', 'cli'], active: 0, temp: null };
for (const width of [320, 375])
	test(`at ${width}: however long the length, the triangle under the tabs turns their page`, () =>
		withApp(async ({ page }) => {
			const turn = async (way, to) => {
				const at = await page.getByRole('button', { name: `${way} page of tabs` }).locator('svg').boundingBox();
				await finger(page, { x: at.x + at.width / 2, y: at.y + at.height / 2 });
				await page.locator(`.root-bar .dot.on[aria-label="page ${to} of 2"]`).waitFor();
			};
			for (const text of ['-m', '1h30m', '+12h45m']) {
				await page.evaluate((text) => window.datum.bar.setPills([text === '-m' ? { id: 'moment', kind: 'moment', text } : { id: 'x', kind: 'dur', text }]), text);
				await says(page, { '-m': 'MOMENT set', '1h30m': '←1h30m set', '+12h45m': '→+12h45m set' }[text]);
				await turn('next', 2);
				assert.deepEqual(await pills(page), [text]);
				await turn('previous', 1);
			}
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/dur-long-${width}.png` });
		}, { ...PHONE, viewport: { width, height: 812 }, home: SEVEN }));

test('beside «full day» a tap is a moment of that day, and a drag a length in its place', () =>
	withFields(async ({ page }) => {
		await page.locator('.time-row [data-date-bubble]').tap();
		await until(() => pills(page), (p) => p.join() === '-D');
		await tap(page);
		await says(page, 'MOMENT set');
		assert.deepEqual((await pills(page)).sort(), ['-D', '-m']);
		await tap(page);
		await until(() => pills(page), (p) => p.join() === '-D');
		await drag(page, -10);
		await says(page, '←10m set');
		assert.deepEqual(await pills(page), ['10m']);
	}));

// da_1j47wl8w, vividn, 2026-12-28: «logarithmic tick mark axis, show current dur above while dragging … after passing 30
// minutes start incrementing by 5 min … get to an hour on the far left side of the screen».
const AXIS = '.time-row [data-tick-axis]';
const OVER = '.time-row [data-time-over]';
/** A finger put down on the bubble: `to(n)` takes it to notch `n`, `x(px)` to there on the screen, `up()` lifts it. */
async function finds(page) {
	const at = await middle(page);
	const axis = lengthAxis(at.x, 375);
	const cdp = await page.context().newCDPSession(page);
	const send = (type, touchPoints) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints });
	await send('touchStart', [at]);
	const x = (x) => send('touchMove', [{ x, y: at.y }]);
	return { x, to: (n) => x(at.x + spot(axis, n)), up: () => send('touchEnd', []) };
}
const over = (page, want) => until(() => page.locator(OVER).textContent(), (seen) => seen === want);

test('a drag reads its length over the axis, by the minute to 30, then by 5, an hour at the left edge, and both go at the lift', () =>
	withFields(async ({ page }) => {
		await page.evaluate(() => Object.defineProperty(navigator, 'vibrate', { value: (ms) => window.buzzed.push(ms) }) && (window.buzzed = []));
		const held = await finds(page);
		await page.locator(`${OVER}.flash`).waitFor({ state: 'attached' });
		await over(page, '1m');
		assert.equal(await page.locator(AXIS).count(), 0);
		for (const [n, want] of [[-1, '1m'], [-30, '30m'], [-31, '35m'], [-33, '45m'], [-36, '1h'], [1, '+1m'], [0, 'dur']]) {
			await held.to(n);
			await page.locator(AXIS).waitFor();
			await over(page, want);
			assert.deepEqual(await pills(page), n ? [want] : []);
		}
		assert.deepEqual(await page.evaluate(() => window.buzzed), [8, 25, 8, 25, 25, 8, 8]);
		assert.equal(await page.locator(`${AXIS} [data-label="-1"]`).textContent(), '1m');
		const labels = await page.locator(`${AXIS} [data-label]`).allTextContents();
		assert.ok(labels.includes('30m') && !labels.some((l) => /[-+−]/.test(l)), labels.join());
		const [row, axis, said, bubble] = await Promise.all(['.time-row', AXIS, OVER, DUR].map((s) => page.locator(s).boundingBox()));
		assert.ok(axis.x <= row.x && axis.x + axis.width >= row.x + row.width, 'the date is not covered');
		assert.ok(said.y > 0 && said.y + said.height <= bubble.y + 4 && said.x + said.width <= 375, `not over the control: ${JSON.stringify(said)}`);
		if (process.env.DATUM_SHOTS) {
			await held.to(-12);
			await over(page, '12m');
			await page.screenshot({ path: `${process.env.DATUM_SHOTS}/dur-axis.png` });
		}
		// The screen's edge is the hour.
		await held.x(0);
		await over(page, '1h');
		await held.up();
		await page.locator(AXIS).waitFor({ state: 'detached' });
		assert.equal(await page.locator(OVER).count(), 0);
		await says(page, '←1h set');

		// From an hour, 5 a notch; and a drag back to 0 leaves what was there.
		const again = await finds(page);
		await over(page, '5m');
		await again.x(374);
		await over(page, '40m');
		await again.to(-3);
		await over(page, '1h15m');
		await again.to(0);
		await over(page, '1h');
		await again.up();
		assert.deepEqual(await pills(page), ['1h']);

		// From none, to the right 20m by the edge, by the minute, and a second drag 20 more; then back to the left by 5.
		await tap(page);
		await says(page, 'dur');
		const right = await finds(page);
		await right.x(374);
		await over(page, '+20m');
		await right.to(13);
		await over(page, '+13m');
		assert.deepEqual(await page.locator(`${AXIS} [data-notch]`).evaluateAll((all) => all.map((i) => +i.dataset.notch).filter((n) => n > 0)), [5, 10, 15, 20]);
		if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/dur-right.png` });
		await right.x(374);
		await right.up();
		assert.deepEqual(await pills(page), ['+20m']);
		const more = await finds(page);
		await more.x(374);
		await over(page, '+40m');
		await more.up();
		await drag(page, -1);
		await says(page, '→+35m set');
	}));
