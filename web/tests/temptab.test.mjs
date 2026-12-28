// The TEMPORARY TAB (da_t8tn2xum), vividn, 2026-12-22: «for the temporary tab that opens, let's have it open in between
// the two center ones on the tab bar, pushing them out just a bit. It can be slightly smaller and should have a dotted
// line around it. to keep it you can long press it to make it pop out and then stick it in the order where you like / it
// should auto close maybe 30s after you leave that tab. When it is closed, there can be a smaller ... button surrounded
// in a dotted line, that let's you open any tempoary tab you want».

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, more, rootTab, tempTab } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const SIX = { names: ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview'], active: 0, temp: null };
const LEFT = SIX.names.slice(0, 3);
const RIGHT = SIX.names.slice(3);
const LEFT_MS = 20_000;

/** The bar in the order drawn, each its layout (the «⋯» itself, the «+» «-»), its box, and how its outline is drawn. */
const drawn = (page) =>
	page.locator('nav.root-bar').evaluate((nav) => {
		const style = (e, pseudo) => getComputedStyle(e, pseudo).borderTopStyle;
		return [...nav.querySelectorAll('.tab, .opener')]
			.map((e) => {
				const { left, top, width, right } = e.getBoundingClientRect();
				const of = e.matches('.opener') ? style(e.querySelector('span')) : style(e, '::after');
				return { name: e.dataset.layout ?? (e.matches('.opener') ? '⋯' : '-'), left, top, width, right, outline: of };
			})
			.sort((a, b) => a.left - b.left || a.top - b.top);
	});
const names = async (page) => (await drawn(page)).map((t) => t.name);
const shows = (page, want) => until(() => names(page), (now) => now.join() === want.join());
const front = (page, name) => rootTab(page, name).and(page.locator('[aria-selected="true"]')).waitFor();
const shot = async (page, name) => process.env.DATUM_SHOTS && page.screenshot({ path: `${process.env.DATUM_SHOTS}/${name}.png` });

/** What stands in the middle: dotted, narrower than the tabs beside it, and touching both. */
async function middle(page, name, narrower) {
	const bar = await drawn(page);
	const at = bar.findIndex((t) => t.name === name);
	const [before, it, beyond] = bar.slice(at - 1, at + 2);
	assert.equal(at, 3, `${name} is not between the third and fourth tabs: ${bar.map((t) => t.name)}`);
	assert.equal(it.outline, 'dotted');
	assert.ok(it.width < before.width * narrower && it.width >= 24, `${name} is ${it.width} wide, a tab ${before.width}`);
	assert.ok(Math.abs(it.left - before.right) <= 1 && Math.abs(it.right - beyond.left) <= 1, `${name} overlaps or leaves a gap`);
	return before.width;
}

/** Holds `name`'s middle until it is up, carries it to `x`, and to `toY` if given, and lets go, once `held` has looked. */
async function drop(page, name, x, held, toY) {
	const box = await rootTab(page, name).locator('.icon').boundingBox();
	const cdp = await page.context().newCDPSession(page);
	const send = (type, touchPoints) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints });
	const [from, y] = [box.x + box.width / 2, box.y + box.height / 2];
	await send('touchStart', [{ x: from, y }]);
	await page.locator('.root-bar [data-lifted]').waitFor();
	for (let i = 1; i <= 8; i++) await send('touchMove', [{ x: from + ((x - from) * i) / 8, y: y + (((toY ?? y) - y) * i) / 8 }]);
	await held?.();
	await shot(page, `temp-drag-${name}`);
	await send('touchEnd', []);
	await page.locator('.root-bar [data-lifted]').waitFor({ state: 'detached' });
}

test('docs opened from elsewhere is a temporary tab in the middle, gone 20 s after it is left; the «⋯» there opens another, which dropped among the tabs stays', () =>
	withApp(
		async (app) => {
			const { page, errors } = app;
			await shows(page, [...LEFT, '⋯', ...RIGHT]);
			const wide = await middle(page, '⋯', 0.95);
			const others = async () => (await drawn(page)).filter((t) => SIX.names.includes(t.name)).map((t) => t.left);
			const places = await others();
			await shot(page, 'temp-opener');
			await page.clock.install();

			await page.evaluate(() => window.datum.shell.openPlace('docs'));
			await front(page, 'docs');
			await shows(page, [...LEFT, 'docs', ...RIGHT]);
			assert.equal(await middle(page, 'docs', 0.95), wide);
			assert.deepEqual(await others(), places, 'a temporary tab moved the others');
			if (process.env.DATUM_SHOTS) await page.waitForTimeout(1500);
			await shot(page, 'temp-open');
			// In front it stays, and left and come back to within the 20 s.
			await page.clock.fastForward(LEFT_MS * 2);
			await rootTab(page, 'collect').click();
			await front(page, 'collect');
			await page.clock.fastForward(LEFT_MS - 5000);
			await rootTab(page, 'docs').click();
			await front(page, 'docs');
			await page.clock.fastForward(LEFT_MS * 2);
			await rootTab(page, 'collect').click();
			await front(page, 'collect');
			await page.clock.fastForward(LEFT_MS - 5000);
			assert.equal(await tempTab(page).count(), 1, 'it closed early');
			await page.clock.fastForward(5000);
			await shows(page, [...LEFT, '⋯', ...RIGHT]);
			await front(page, 'collect');

			await more(page, 'settings');
			await front(page, 'settings');
			await middle(page, 'settings', 0.95);
			const home = (await drawn(page))[0];
			await drop(page, 'settings', home.right + 4);
			const kept = ['welcome', 'settings', 'fieldlist', '⋯', 'collect', 'analyze', 'sync'];
			await shows(page, kept);
			assert.equal(await tempTab(page).count(), 0, 'it is still temporary');
			await rootTab(page, 'welcome').click();
			await front(page, 'welcome');
			await page.clock.fastForward(LEFT_MS * 2);
			await app.reload();
			await shows(page, kept);
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, home: SIX }
	));

test('left, a hand sweeps once round behind it until it goes; come back to, the sweep is off, and left again it starts over', () =>
	withApp(
		async ({ page, errors }) => {
			const sweep = page.locator('.root-bar .temp .sweep');
			/** How far round the hand is, 0 to 1. */
			const swept = () => sweep.evaluate((e) => parseFloat(e.style.getPropertyValue('--swept')));
			const near = (want) => until(swept, (at) => Math.abs(at - want) < 0.1);
			await shows(page, [...LEFT, '⋯', ...RIGHT]);
			await page.clock.install();
			await page.evaluate(() => window.datum.shell.open('docs'));
			await front(page, 'docs');
			assert.equal(await sweep.count(), 0, 'it sweeps in front');
			await rootTab(page, 'collect').click();
			await near(0);
			await page.clock.runFor(LEFT_MS * 0.6);
			await near(0.6);
			await shot(page, 'temp-sweep');
			await rootTab(page, 'docs').click();
			await front(page, 'docs');
			await sweep.waitFor({ state: 'detached' });
			await rootTab(page, 'collect').click();
			await near(0);
			await page.clock.runFor(LEFT_MS);
			await shows(page, [...LEFT, '⋯', ...RIGHT]);
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, home: SIX }
	));

test('dropped back in the middle it is kept there; a tab dragged past it leaves it in the middle', () =>
	withApp(
		async ({ page, errors }) => {
			await page.evaluate(() => window.datum.shell.open('docs'));
			await shows(page, [...LEFT, 'docs', ...RIGHT]);
			const bar = await drawn(page);
			await drop(page, 'fieldlist', bar[4].right - 10);
			await shows(page, ['welcome', 'collect', 'analyze', 'docs', 'fieldlist', 'sync', 'dayview']);
			assert.equal(await tempTab(page).getAttribute('data-layout'), 'docs');
			await drop(page, 'docs', bar[3].left + bar[3].width / 2 + 10);
			await shows(page, ['welcome', 'collect', 'analyze', '⋯', 'docs', 'fieldlist', 'sync']);
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, home: SIX }
	));

test('a tap on it in front opens the chooser, not the tab menu, and the pick takes its place', () =>
	withApp(
		async ({ page, errors }) => {
			await page.evaluate(() => window.datum.shell.open('docs'));
			await front(page, 'docs');
			await tempTab(page).click();
			await page.locator('[role="menu"]:not([aria-busy="true"])').waitFor();
			await page.getByRole('menuitem', { name: 'New layout' }).waitFor();
			assert.equal(await page.getByRole('menuitem', { name: /^(Modify|Choose) layout$/ }).count(), 0);
			await shot(page, 'temp-chooser');
			await page.getByRole('menuitem', { name: 'settings', exact: true }).click();
			await front(page, 'settings');
			await shows(page, [...LEFT, 'settings', ...RIGHT]);
			assert.equal(await tempTab(page).getAttribute('data-layout'), 'settings');
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, home: SIX }
	));

for (const slot of ['⋯', 'docs'])
	test(`a tab dragged makes the middle, «${slot}», a ✕: let go there it closes, elsewhere it does not`, () =>
		withApp(
			async (app) => {
				const { page, errors } = app;
				const closer = page.locator('.root-bar .closer');
				if (slot === 'docs') await page.evaluate(() => window.datum.shell.open('docs'));
				await shows(page, [...LEFT, slot, ...RIGHT]);
				const bar = await drawn(page);
				const at = bar[3].left + bar[3].width / 2;
				/** The ✕ is there, as wide as the slot, and says whether letting go closes. */
				const crossed = (over) => async () => {
					await closer.and(page.locator(over ? '.over' : ':not(.over)')).waitFor();
					assert.ok(Math.abs((await closer.boundingBox()).width - bar[3].width) < 0.1, 'the ✕ is not the slot’s width');
					assert.equal(await closer.locator('svg').count(), 1);
				};
				assert.equal(await closer.count(), 0);

				await drop(page, 'fieldlist', bar[2].right - 12, crossed(false));
				await shows(page, ['welcome', 'collect', 'fieldlist', slot, ...RIGHT]);
				assert.equal(await closer.count(), 0, 'the ✕ stays after the drag');

				await drop(page, 'fieldlist', at, crossed(true));
				// The others in their order, the last place the «+»'s.
				const left = ['welcome', 'collect', 'analyze', slot, 'sync', 'dayview', '-'];
				await shows(page, left);
				// In the list too, which a swipe walks, the temporary tab is in the middle.
				if (slot === 'docs')
					assert.equal(await page.evaluate(() => window.datum.layout.current().root.tabs.findIndex((t) => t.temp)), 3);
				await app.reload();
				await shows(page, left);
				assert.deepEqual(errors, []);
			},
			{ ...PHONE, home: SIX }
		));

test('a tab let go 60px above the ✕ closes within its x, and not beside it', () =>
	withApp(
		async ({ page, errors }) => {
			const closer = page.locator('.root-bar .closer');
			await shows(page, [...LEFT, '⋯', ...RIGHT]);
			const slot = (await drawn(page))[3];
			const above = slot.top - 60;
			await drop(page, 'fieldlist', slot.left - 8, () => closer.and(page.locator(':not(.over)')).waitFor(), above);
			await shows(page, ['welcome', 'collect', 'fieldlist', '⋯', ...RIGHT]);
			await drop(page, 'fieldlist', slot.left + slot.width / 2, () => closer.and(page.locator('.over')).waitFor(), above);
			await shows(page, ['welcome', 'collect', 'analyze', '⋯', 'sync', 'dayview', '-']);
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, home: SIX }
	));

test('the temporary tab dragged shows no ✕', () =>
	withApp(
		async ({ page }) => {
			await page.evaluate(() => window.datum.shell.open('docs'));
			await shows(page, [...LEFT, 'docs', ...RIGHT]);
			const bar = await drawn(page);
			await drop(page, 'docs', bar[0].right + 4, async () => assert.equal(await page.locator('.closer').count(), 0));
			await shows(page, ['welcome', 'docs', 'fieldlist', '⋯', 'collect', 'analyze', 'sync']);
		},
		{ ...PHONE, home: SIX }
	));

test('changed and not saved, it closes and opens again with its changes; a changed preview, which has no draft, stays', () =>
	withApp(
		async ({ page, errors }) => {
			const tall = () => page.evaluate(() => window.datum.layout.current().root.tabs.find((t) => t.temp)?.tall);
			/** The tab in front made taller, as «Taller than the screen» does, then left for longer than it stays. */
			const changeAndLeave = async (name) => {
				await front(page, name);
				await page.evaluate(() =>
					window.datum.layout.apply((l) => ({ ...l, root: { ...l.root, tabs: l.root.tabs.map((t, i) => (i === l.root.active ? { ...t, tall: 1.5 } : t)) } }))
				);
				await page.locator('.root-bar .temp.modified').waitFor();
				await rootTab(page, 'collect').click();
				await front(page, 'collect');
				await page.clock.fastForward(LEFT_MS * 2);
			};
			await shows(page, [...LEFT, '⋯', ...RIGHT]);
			await page.clock.install();
			await more(page, 'docs');
			await changeAndLeave('docs');
			await shows(page, [...LEFT, '⋯', ...RIGHT]);
			await more(page, 'docs');
			await front(page, 'docs');
			assert.equal(await tall(), 1.5, 'the change went with the tab');
			assert.equal(await page.locator('.root-bar .temp.modified').count(), 1);

			await page.evaluate(() => window.datum.shell.openPreview('a-link', 'docs'));
			await changeAndLeave('a-link');
			assert.equal(await tempTab(page).getAttribute('data-layout'), 'a-link', 'a changed preview closed');
			assert.equal(await tall(), 1.5);
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, home: SIX }
	));

test('a reload keeps it in front, and closes it where it was left', () =>
	withApp(
		async (app) => {
			const { page } = app;
			await page.evaluate(() => window.datum.shell.open('docs'));
			await front(page, 'docs');
			await app.reload();
			await front(page, 'docs');
			await middle(page, 'docs', 0.95);
			await rootTab(page, 'sync').click();
			await front(page, 'sync');
			await app.reload();
			await shows(page, [...LEFT, '⋯', ...RIGHT]);
			await front(page, 'sync');
		},
		{ ...PHONE, home: SIX }
	));

test('down a rail too: in the middle, and moved to the end it is kept', () =>
	withApp(
		async ({ page }) => {
			await page.evaluate(() => window.datum.shell.open('docs'));
			await shows(page, [...LEFT, 'docs', ...RIGHT, '-']);
			await shot(page, 'temp-rail');
			await page.evaluate(() => {
				const { layout, shell } = window.datum;
				return shell.placeTab(layout.current().root.tabs.find((t) => t.temp).id, 6);
			});
			await shows(page, [...LEFT, 'analyze', '⋯', 'sync', 'dayview', 'docs', '-']);
			await shot(page, 'temp-rail-opener');
		},
		{ ...DESKTOP, home: SIX }
	));

test('down a rail the middle is a ✕ for a mouse’s drag too', () =>
	withApp(
		async ({ page }) => {
			await shows(page, [...LEFT, '⋯', ...RIGHT, '-']);
			const slot = (await drawn(page))[3];
			const box = await rootTab(page, 'sync').boundingBox();
			await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
			await page.mouse.down();
			// Beside the rail, level with it.
			await page.mouse.move(slot.right + 60, slot.top + 20, { steps: 8 });
			await page.locator('.root-bar .closer.over').waitFor();
			await shot(page, 'temp-rail-closer');
			await page.mouse.up();
			await shows(page, [...LEFT, '⋯', 'analyze', 'dayview', '-']);
		},
		{ ...DESKTOP, home: SIX }
	));
