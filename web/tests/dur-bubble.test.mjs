// The dur bubble, right of the clock (da_soo21fn6), is the length pill and `-m`. vividn, 2026-12-22: «if no field is
// selected, then it should say dur, and tapping it switches to moment … widgets that show fields should filter to those
// that can take dur or are MOMENT kind respectively». On a phone, by touch.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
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
const drag = async (page, dx) => {
	const from = await middle(page);
	await finger(page, from, { x: from.x + dx, y: from.y });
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

		await drag(page, -30);
		await says(page, '←10m set');
		assert.deepEqual(await pills(page), ['10m']);
		assert.equal(await page.locator('.prompt-bar .pill').count(), 0);
		// One axis through none.
		await drag(page, 60);
		await says(page, '→+15m set');
		await tap(page);
		await says(page, 'dur');

		// Over a moment, a drag is a length in its place.
		await tap(page);
		await drag(page, -30);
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
			await drag(page, -30);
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
		await drag(page, -30);
		assert.equal(await face(page), 'MOMENT');
		assert.deepEqual(await pills(page), ['coffee']);

		await setField(page, null);
		await says(page, 'dur');
		await drag(page, -30);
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
		await drag(page, -30);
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
				await drag(page, -30);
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
			await drag(page, -30);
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
		await drag(page, -30);
		await says(page, '←10m set');
		assert.deepEqual(await pills(page), ['10m']);
	}));
