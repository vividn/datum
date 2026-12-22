// Dragging a root tab along the bar of destinations reorders the root tabs (da-w19ny).
// vividn: «Let's allow dragging to reorder root level tabs». On a desktop the
// bar is a rail down the left (da_ny50xf4t), so a tab is dragged up and down it;
// on a phone, along the bar at the foot.
//
// A mouse picks a tab up by moving it; a finger by holding it, because a
// sideways finger on the phone's bar turns its page. Held, the tab lifts, and the
// others slide apart to leave the gap it would fall into (da_zakusoko), along
// the bar's curve on a phone. Either way the tab in
// front stays in front, a reload keeps the order, and a drag never also
// switches or opens the menu. The finger is a real touch through CDP.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, boxOf } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/**
 * This device's open list `names`, with `active` in front — written over
 * the harness's `main` once, on the first load, so a reload reads what the
 * page left there.
 */
const opened = (names, active) => ({
	prepare: (context) =>
		context.addInitScript((json) => {
			if (sessionStorage.getItem('reorder.seeded')) return;
			sessionStorage.setItem('reorder.seeded', '1');
			localStorage.setItem('datum.layout.root.v1', json);
		}, JSON.stringify({ names, active }))
});

const tab = (page, name) => page.locator('.root-bar [role="tab"]', { hasText: new RegExp(`^\\s*${name}\\s*•?\\s*$`) });
const rootTabs = (page) =>
	page.locator('.root-bar [role="tab"]').evaluateAll((all) => all.map((b) => b.textContent.replace('•', '').trim()));
const shown = (page) =>
	page.locator('.root-bar [role="tab"][aria-selected="true"]').evaluate((b) => b.textContent.replace('•', '').trim());
/** Waits for `name` to be the tab in front: a switch lands a frame after the tap or click resolves (da-qwdm0). */
const front = (page, name) => tab(page, name).and(page.locator('[aria-selected="true"]')).waitFor();
/** Each tab's name and its middle: the icon's, across the bar and down. */
const middles = (page) =>
	page.locator('.root-bar [role="tab"]').evaluateAll((all) =>
		Object.fromEntries(
			all.map((t) => {
				const box = t.querySelector('.icon').getBoundingClientRect();
				return [t.textContent.replace('•', '').trim(), { x: box.x + box.width / 2, y: box.y + box.height / 2 }];
			})
		)
	);
/** Waits until each tab named in `want` stands where the tab it maps to stood in `homes`: within `by` px along `axis`. */
const stands = (page, homes, want, axis, by = 1) =>
	until(
		() => middles(page),
		(now) => Object.entries(want).every(([name, at]) => Math.abs(now[name][axis] - homes[at][axis]) < by)
	);
const lifted = (page) => page.locator('.root-bar [data-lifted]').evaluateAll((all) => all.map((t) => t.textContent.replace('•', '').trim()));
const menuOpen = (page) => page.locator('[role="menu"]').count();

/** A mouse press on `from`'s middle, carried in steps to (x, y), and held there. */
async function carry(page, from, x, y) {
	const box = await boxOf(from);
	await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
	await page.mouse.down();
	const [x0, y0] = [box.x + box.width / 2, box.y + box.height / 2];
	for (let i = 1; i <= 8; i++) await page.mouse.move(x0 + ((x - x0) * i) / 8, y0 + ((y - y0) * i) / 8);
}

const THREE = opened(['main', 'tail', 'cli'], 1);

describe('a root tab dragged down the rail on a desktop', () => {
	test('the third dropped before the first moves there, the tab in front stays in front, and a reload keeps it', async () => {
		await withApp(
			async (app) => {
				const { page, errors } = app;
				assert.deepEqual(await rootTabs(page), ['main', 'tail', 'cli']);
				assert.equal(await shown(page), 'tail');
				const first = await boxOf(tab(page, 'main'));
				const homes = await middles(page);
				await page.evaluate(() =>
					addEventListener('gotpointercapture', (e) => (window.__captured = e.target.textContent.trim()), true)
				);
				await carry(page, tab(page, 'cli'), first.x + first.width / 2, first.y + 3);
				// The drop position is drawn: the other two have moved down, and the first place is the gap.
				await stands(page, homes, { main: 'tail', tail: 'cli' }, 'y');
				// And the tab holds the pointer, so a release outside the window still lands.
				assert.equal(await page.evaluate(() => window.__captured), 'cli');
				await page.mouse.up();
				assert.deepEqual(await rootTabs(page), ['cli', 'main', 'tail']);
				assert.equal(await shown(page), 'tail');
				assert.equal(await menuOpen(page), 0, 'the drag opened a menu');
				await stands(page, homes, { cli: 'main', main: 'tail', tail: 'cli' }, 'y');
				await until(() => lifted(page), (up) => up.length === 0);
				await app.reload();
				assert.deepEqual(await rootTabs(page), ['cli', 'main', 'tail']);
				assert.equal(await shown(page), 'tail');
				assert.deepEqual(errors, []);
			},
			{ ...DESKTOP, ...THREE }
		);
	});

	test('a plain click still switches, and a slow one; dragging the tab in front opens no menu; Escape puts a drag back', async () => {
		await withApp(
			async ({ page, errors }) => {
				await tab(page, 'main').click();
				await front(page, 'main');
				assert.equal(await shown(page), 'main');
				assert.deepEqual(await rootTabs(page), ['main', 'tail', 'cli']);
				// Held past a hold, on a tab not in front, which a hold does nothing on: a click all the same
				// (da_ap2uxdt4, a loaded runner's click).
				await tab(page, 'tail').click({ delay: 600 });
				await front(page, 'tail');
				await tab(page, 'main').click();
				await front(page, 'main');

				// The tab in front is its menu's button: dragged, it moves and opens nothing.
				const last = await boxOf(tab(page, 'cli'));
				const homes = await middles(page);
				await carry(page, tab(page, 'main'), last.x + last.width / 2, last.y + last.height - 3);
				await stands(page, homes, { tail: 'main', cli: 'tail' }, 'y');
				await page.mouse.up();
				assert.deepEqual(await rootTabs(page), ['tail', 'cli', 'main']);
				assert.equal(await shown(page), 'main');
				assert.equal(await menuOpen(page), 0, 'dragging the tab in front opened its menu');

				// Escape: nothing moves, nothing switches, and the gap closes.
				await stands(page, homes, { tail: 'main', cli: 'tail', main: 'cli' }, 'y');
				const first = await boxOf(tab(page, 'tail'));
				await carry(page, tab(page, 'cli'), first.x + first.width / 2, first.y + 3);
				await stands(page, homes, { tail: 'tail', main: 'cli' }, 'y');
				await page.keyboard.press('Escape');
				await stands(page, homes, { tail: 'main', cli: 'tail', main: 'cli' }, 'y');
				await page.mouse.up();
				assert.deepEqual(await rootTabs(page), ['tail', 'cli', 'main']);
				assert.equal(await shown(page), 'main');
				assert.deepEqual(errors, []);
			},
			{ ...DESKTOP, ...THREE }
		);
	});
});

/** Six tabs, a phone's bar full, the last in the slot. */
const SIX = opened(['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'docs'], 2);
/** How far down the bar's drawn foot is at `x`, on the screen. */
const footAt = (page, x) =>
	page.locator('.root-bar .arch.foot path').evaluate((path, x) => {
		const at = path.getScreenCTM();
		const length = path.getTotalLength();
		const points = Array.from({ length: 4001 }, (_, k) => path.getPointAtLength((length * k) / 4000).matrixTransform(at));
		return points.reduce((best, p) => (Math.abs(p.x - x) < Math.abs(best.x - x) ? p : best)).y;
	}, x);
const scaleOf = (page, name) => tab(page, name).evaluate((t) => Number(getComputedStyle(t).scale) || 1);

/** A finger on `name`'s icon, held until it is up, then moved by `to`, and taken off by `off`. */
async function finger(page, name) {
	const { x, y } = (await middles(page))[name];
	const cdp = await page.context().newCDPSession(page);
	const send = (type, touchPoints) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints });
	let at = x;
	await send('touchStart', [{ x, y }]);
	await until(() => lifted(page), (up) => up.join() === name);
	return {
		to: async (next) => {
			const from = at;
			for (let i = 1; i <= 8; i++) await send('touchMove', [{ x: (at = from + (next - from) * (i / 8)), y }]);
		},
		off: () => send('touchEnd', [])
	};
}

for (const reducedMotion of ['no-preference', 'reduce'])
	describe(`a root tab dragged on a phone, motion ${reducedMotion}`, () => {
		test('held it lifts; dragged two places the others leave its gap, and it rides the curve; dropped it is there, and a reload keeps it', async () => {
			await withApp(
				async (app) => {
					const { page, errors } = app;
					await page.emulateMedia({ reducedMotion });
					const homes = await middles(page);
					const held = await finger(page, 'Fields');
					// Up before any move, larger, and nobody else has moved.
					await until(() => scaleOf(page, 'Fields'), (scale) => scale > 1.1);
					await stands(page, homes, { Home: 'Home', Collect: 'Collect', Analyze: 'Analyze' }, 'x');
					// How far it rides from midway between the flat top and the foot: on the slope, over the flat middle, on the slope beyond.
					const top = (await boxOf(page.locator('.root-bar .arch').first())).y;
					const under = async () => {
						const { x, y } = (await middles(page)).Fields;
						return y - (top + (await footAt(page, x))) / 2;
					};
					const rides = [await under()];
					await held.to(homes.Analyze.x + 5);
					await stands(page, homes, { Home: 'Home', Collect: 'Fields', Analyze: 'Collect', Sync: 'Sync' }, 'x');
					await stands(page, homes, { Collect: 'Fields', Analyze: 'Collect' }, 'y');
					rides.push(await under());
					if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/drag-${reducedMotion}.png` });
					await held.to(homes.Sync.x - 12);
					await until(async () => (await middles(page)).Fields.x, (x) => Math.abs(x - homes.Sync.x + 12) < 1);
					rides.push(await under());
					if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/slope-${reducedMotion}.png` });
					assert.ok(Math.max(...rides) - Math.min(...rides) <= 2, `off the curve: ${rides}`);
					// Back, and the gap follows it.
					await held.to(homes.Analyze.x + 5);
					await stands(page, homes, { Collect: 'Fields', Analyze: 'Collect', Sync: 'Sync' }, 'x');
					await held.off();
					const order = ['Home', 'Collect', 'Analyze', 'Fields', 'Sync', 'docs'];
					await until(() => rootTabs(page), (now) => now.join() === order.join());
					await stands(page, homes, { Fields: 'Analyze' }, 'x');
					await until(() => lifted(page), (up) => up.length === 0);
					assert.equal(await shown(page), 'Collect');
					assert.equal(await menuOpen(page), 0, 'the drag opened a menu');
					await app.reload();
					assert.deepEqual(await rootTabs(page), order);
					assert.equal(await shown(page), 'Collect');
					assert.deepEqual(errors, []);
				},
				{ ...PHONE, ...SIX }
			);
		});
	});

test('a tab dropped on the slot takes it, and the tab from past the bar it drew stands beside it; a drag either way turns no page, though pages wrap', async () => {
	await withApp(
		async ({ page, errors }) => {
			// `placed` 7: a second page with `cli` first, the slot last, drawing `backups` from past the bar.
			await until(() => rootTabs(page), (now) => now.length === 2);
			const homes = await middles(page);
			const [first, last] = await rootTabs(page);
			const held = await finger(page, first);
			// The slot's icon is 12px left of its middle, for the «⋮».
			await held.to(homes[last].x + 20);
			await stands(page, homes, { [last]: first }, 'x', 13);
			await held.off();
			await until(() => rootTabs(page), (now) => now.join() === [last, first].join());
			await stands(page, homes, { [last]: first, [first]: last }, 'x');
			assert.equal(await page.locator('.root-bar .dot.on').getAttribute('aria-label'), 'page 2 of 2');
			// And back, leftward, which as a swipe would go round to the first page.
			await until(() => lifted(page), (up) => up.length === 0);
			const back = await finger(page, first);
			await back.to(homes[first].x - 5);
			await back.off();
			await until(() => rootTabs(page), (now) => now.join() === [first, last].join());
			assert.equal(await page.locator('.root-bar .dot.on').getAttribute('aria-label'), 'page 2 of 2');
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, prepare: (context) => context.addInitScript(() => localStorage.setItem('datum.layout.wrap.v1', 'on')), home: { names: ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview', 'cli', 'docs', 'backups'], active: 8, placed: 7 } }
	);
});
