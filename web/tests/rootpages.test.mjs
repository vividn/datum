// The root tab bar has pages (da_3bm7lfg2), vividn, 2026-12-21: «add pages to the tab bar, so that you can swipe left
// and right and get to more layouts easily. The last one can be the tempoary one wherever it is». The tabs, a
// page's six at a time; a swipe or PageDown/PageUp turns the page.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { PHONE, swipe } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/** The page's places in the order drawn: each its layout, the «+» itself. */
const bar = (page) =>
	page.locator('nav.root-bar').evaluate((nav) =>
		[...nav.querySelectorAll('.tab')]
			.sort((a, b) => a.getBoundingClientRect().left - b.getBoundingClientRect().left)
			.map((t) => t.dataset.layout ?? '+')
	);

/** Seven tabs: two pages. */
const HOME = {
	names: ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview', 'cli'],
	active: 0,
	temp: null
};
const FIRST = ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview'];
const LAST = ['cli', '+'];

async function swipeBar(page, dx) {
	const box = await page.locator('nav.root-bar').boundingBox();
	await swipe(page, box.x + box.width / 2 - dx / 2, box.y + box.height / 2, dx, 0);
}

test('a swipe on the bar turns its page, each with the «⋯» in its middle', () =>
	withApp(
		async ({ page }) => {
			await page.locator('nav.root-bar[aria-busy="false"]').waitFor();
			await until(() => bar(page), (b) => b.join() === FIRST.join());
			assert.equal(await page.locator('nav.root-bar .dot').count(), 2, 'two pages, two dots');
			assert.equal(await page.locator('nav.root-bar .opener').count(), 1);

			await swipeBar(page, -200);
			await until(() => bar(page), (b) => b.join() === LAST.join());
			assert.equal(await page.locator('nav.root-bar .dot.on').getAttribute('aria-label'), 'page 2 of 2');
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/rootpages.png` });
			assert.equal(await page.locator('nav.root-bar [aria-selected="true"]').count(), 0, 'a swipe opens nothing: the tab in front is on the first page');

			await swipeBar(page, 200);
			await until(() => bar(page), (b) => b.join() === FIRST.join());
		},
		{ ...PHONE, home: HOME }
	));

/** A finger on the bar: `to(dx, ms)` moves it to `dx` px from where it went down, `ms` later; `up(ms)` lifts it. */
async function finger(page) {
	const cdp = await page.context().newCDPSession(page);
	const box = await page.locator('nav.root-bar').boundingBox();
	const [x, y] = [box.x + box.width * 0.7, box.y + 20];
	let timestamp = Date.now() / 1000;
	const send = (type, touchPoints, ms) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints, timestamp: (timestamp += ms / 1000) });
	await send('touchStart', [{ x, y }], 0);
	return { to: (dx, ms) => send('touchMove', [{ x: x + dx, y }], ms), up: (ms) => send('touchEnd', [], ms) };
}

/** Where a tab or a passing page's first tab is, across the screen. */
const leftOf = (page, selector) => page.locator(`nav.root-bar ${selector}`).first().evaluate((el) => el.getBoundingClientRect().left);

// da_929e0508, vividn, 2026-12-24: «add nice swiping animation between pages of the tab bar», «follow and have momentum».
test('the tabs follow the finger, the next page beside them; a slow short swipe springs back, a fast one goes a page on', () =>
	withApp(
		async ({ page, errors }) => {
			await until(() => bar(page), (b) => b.join() === FIRST.join());
			const tab = '[data-layout="welcome"]';
			const home = await leftOf(page, tab);
			const width = await page.locator('nav.root-bar').evaluate((nav) => nav.clientWidth);
			const on = (n) => page.locator(`nav.root-bar .dot.on[aria-label="page ${n} of 2"]`).waitFor();
			const near = (a, b) => assert.ok(Math.abs(a - b) < 1, `${a} is not ${b}`);

			let touch = await finger(page);
			await touch.to(-10, 100);
			await until(() => leftOf(page, tab), (x) => Math.abs(x - (home - 10)) < 1);
			await touch.to(-90, 400);
			await until(() => leftOf(page, tab), (x) => Math.abs(x - (home - 90)) < 1);
			near(await leftOf(page, '.passing .tab'), home - 90 + width);
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/rootpages-midswipe.png` });
			await touch.up(300);
			await until(() => page.locator('nav.root-bar.sliding').count(), (n) => n === 0);
			await on(1);
			near(await leftOf(page, tab), home);

			// As far, and fast.
			touch = await finger(page);
			for (const dx of [-30, -60, -90]) await touch.to(dx, 16);
			await touch.up(8);
			await on(2);
			await until(() => bar(page), (b) => b.join() === LAST.join());
			near(await leftOf(page, '[data-layout="cli"]'), home);

			// No page that way: it gives, less than the finger goes, and comes back.
			touch = await finger(page);
			await touch.to(-150, 100);
			const given = await until(() => leftOf(page, '[data-layout="cli"]'), (x) => x < home - 1);
			assert.ok(given > home - 100, `it went ${home - given}`);
			await touch.up(8);
			await until(() => page.locator('nav.root-bar.sliding').count(), (n) => n === 0);
			await on(2);
			near(await leftOf(page, '[data-layout="cli"]'), home);
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, home: HOME }
	));

test('a tab lifted by a second finger mid-swipe ends the swipe, the tabs back in their places', () =>
	withApp(
		async ({ page }) => {
			await until(() => bar(page), (b) => b.join() === FIRST.join());
			const cdp = await page.context().newCDPSession(page);
			const send = (type, ...touchPoints) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints });
			const box = await page.locator('nav.root-bar').boundingBox();
			const one = (dx) => ({ id: 1, x: box.x + box.width * 0.7 + dx, y: box.y + 20 });
			await send('touchStart', one(0));
			await send('touchMove', one(-60));
			await page.locator('nav.root-bar.sliding').waitFor();
			const tab = await page.locator('nav.root-bar [data-layout="collect"]').boundingBox();
			const two = { id: 2, x: tab.x + tab.width / 2, y: tab.y + 20 };
			await send('touchStart', one(-60), two);
			await page.locator('nav.root-bar [data-dragging]').waitFor();
			await send('touchMove', one(-70), two);
			await until(() => page.locator('nav.root-bar.sliding').count(), (n) => n === 0);
			await send('touchEnd');
		},
		{ ...PHONE, home: HOME }
	));

test('under reduced motion a swipe turns the page and moves no tab', () =>
	withApp(
		async ({ page }) => {
			await page.emulateMedia({ reducedMotion: 'reduce' });
			await until(() => bar(page), (b) => b.join() === FIRST.join());
			const home = await leftOf(page, '[data-layout="welcome"]');
			const touch = await finger(page);
			for (const dx of [-30, -60, -90]) await touch.to(dx, 16);
			await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
			assert.equal(await leftOf(page, '[data-layout="welcome"]'), home);
			await touch.up(8);
			await until(() => bar(page), (b) => b.join() === LAST.join());
		},
		{ ...PHONE, home: HOME }
	));

test('PageDown and PageUp turn the page; a pick from the «+» joins the tabs', () =>
	withApp(
		async ({ page }) => {
			await page.locator('nav.root-bar[aria-busy="false"]').waitFor();
			await until(() => bar(page), (b) => b.join() === FIRST.join());
			await page.locator('nav.root-bar [aria-selected="true"]').focus();
			await page.keyboard.press('PageDown');
			await until(() => bar(page), (b) => b.join() === LAST.join());

			await page.locator('nav.root-bar .plus').click();
			await page.getByRole('menuitem', { name: /backups/i }).click();
			await until(() => bar(page), (b) => b.join() === ['cli', 'backups', '+'].join());
			await until(
				() => page.evaluate(() => JSON.parse(localStorage.getItem('datum.layout.root.v1')).names),
				(n) => n.join() === [...HOME.names, 'backups'].join()
			);

			await page.locator('nav.root-bar [aria-selected="true"]').focus();
			await page.keyboard.press('PageUp');
			await until(() => bar(page), (b) => b.join() === FIRST.join());
		},
		{ viewport: { width: 400, height: 800 }, home: HOME }
	));

/** Five tabs and the «+»: one page, full. */
const FIVE = { names: FIRST.slice(0, 5), active: 0, temp: null };

/** The «+» tapped and `name` picked; where the «+»'s middle was across the bar at each frame till it rested. */
async function add(page, name) {
	const box = await page.locator('nav.root-bar .plus').boundingBox();
	await page.touchscreen.tap(box.x + box.width / 2, box.y + box.height / 2);
	const row = page.getByRole('menuitem', { name, exact: true });
	await row.waitFor();
	await page.evaluate(() => {
		const seen = (window.seen = []);
		const middle = () => {
			const b = document.querySelector('nav.root-bar .plus')?.getBoundingClientRect();
			if (b) seen.push(b.left + b.width / 2);
			requestAnimationFrame(middle);
		};
		middle();
	});
	await row.tap();
	await page.locator(`nav.root-bar [data-layout="${name}"], nav.root-bar .dot.on[aria-label^="page 2"]`).first().waitFor();
	return until(() => page.evaluate(() => window.seen), (s) => s.at(-1) !== s[0] && s.slice(-10).every((x) => x === s.at(-1)));
}

// da_18rftrrl, vividn, 2026-12-22: «the final entry in the tab bar list should be a + which let's you select a layout to
// go there … It should animate smoothly over the tab curve».
for (const motion of ['no-preference', 'reduce'])
	test(`the last entry is a «+»: a pick is a tab in its place, the «+» one on, and on the next page past a full one (motion: ${motion})`, () =>
		withApp(
			async ({ page, errors }) => {
				await page.emulateMedia({ reducedMotion: motion });
				const shot = async (name) => process.env.DATUM_SHOTS && motion !== 'reduce' && page.screenshot({ path: `${process.env.DATUM_SHOTS}/${name}.png` });
				/** The frames between where it was and where it rests: some, each nearer; none where motion is reduced. */
				const slid = (seen) => {
					const between = seen.filter((x) => x !== seen[0] && x !== seen.at(-1));
					const way = Math.sign(seen.at(-1) - seen[0]);
					assert.ok(seen.every((x, i) => i === 0 || (x - seen[i - 1]) * way >= 0), `it went back: ${seen}`);
					assert.equal(between.length > 0, motion !== 'reduce', `between: ${between}`);
				};
				const four = FIRST.slice(0, 4);
				await until(() => bar(page), (b) => b.join() === [...four, '+'].join());
				await shot('plus-before');
				slid(await add(page, 'docs'));
				assert.deepEqual(await bar(page), [...four, 'docs', '+']);
				await shot('plus-after');
				assert.equal(await page.locator('nav.root-bar [aria-selected="true"]').getAttribute('data-layout'), 'docs');

				// The page is full: the «+» crosses the bar to the next, and the page turns with it.
				slid(await add(page, 'backups'));
				assert.deepEqual(await bar(page), ['+']);
				assert.equal(await page.locator('nav.root-bar .dot.on').getAttribute('aria-label'), 'page 2 of 2');
				await shot('plus-next-page');
				await swipeBar(page, 200);
				await until(() => bar(page), (b) => b.join() === [...four, 'docs', 'backups'].join());
				assert.deepEqual(errors, []);
			},
			{ ...PHONE, home: { names: FIRST.slice(0, 4), active: 0, temp: null } }
		));

/** Fourteen tabs: three pages. */
const THREE = { names: [...HOME.names, 'docs', 'backups', 'settings', 'tail', 'nowview', 'chart', 'stats'], active: 0, temp: null };
const [PREV, NEXT] = ['previous page of tabs', 'next page of tabs'];

/** Waits for page `at` of `of` to show, then the arrows drawn. */
async function arrowsOn(page, at, of) {
	await page.locator(`nav.root-bar .dot.on[aria-label="page ${at} of ${of}"]`).waitFor();
	return page.locator('nav.root-bar .turn').evaluateAll((all) => all.map((b) => b.ariaLabel));
}

/** A tap where the triangle is drawn. */
async function tapArrow(page, name) {
	const box = await page.getByRole('button', { name }).locator('svg').boundingBox();
	await page.touchscreen.tap(box.x + box.width / 2, box.y + box.height / 2);
}

test('a triangle beside the dots turns to the page that way, and none stands at an end', () =>
	withApp(
		async ({ page }) => {
			assert.deepEqual(await arrowsOn(page, 1, 3), [NEXT]);
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/arrows-first.png` });
			// In the brand's row, under the tabs (da_wf1dkjjt): every point of a tab is the tab's.
			const next = await page.getByRole('button', { name: NEXT }).boundingBox();
			assert.ok(next.width >= 44 && next.height >= 28, JSON.stringify(next));
			assert.ok(
				await page.locator('nav.root-bar .tab').last().evaluate((tab) => {
					const r = tab.getBoundingClientRect();
					return [0.05, 0.45, 0.7, 0.95].every((y) => [2, r.width / 2, r.width - 2].every((x) => tab.contains(document.elementFromPoint(r.left + x, r.top + y * r.height))));
				})
			);
			await tapArrow(page, NEXT);
			assert.deepEqual(await arrowsOn(page, 2, 3), [PREV, NEXT]);
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/arrows-middle.png` });
			await tapArrow(page, NEXT);
			assert.deepEqual(await arrowsOn(page, 3, 3), [PREV]);
			// Off, a swipe past the end stays; the one back after it shows it did.
			await swipeBar(page, -200);
			await swipeBar(page, 200);
			await arrowsOn(page, 2, 3);
		},
		{ ...PHONE, home: THREE }
	));

test('«Wrap tabs when swiping» on, the pages go round by arrow, swipe and key', () =>
	withApp(
		async ({ page }) => {
			await page.evaluate(() => localStorage.setItem('datum.layout.wrap.v1', 'on'));
			await page.reload();
			assert.deepEqual(await arrowsOn(page, 1, 3), [PREV, NEXT]);
			await tapArrow(page, PREV);
			assert.deepEqual(await arrowsOn(page, 3, 3), [PREV, NEXT]);
			await swipeBar(page, -200);
			await arrowsOn(page, 1, 3);
			await page.locator('nav.root-bar [aria-selected="true"]').focus();
			await page.keyboard.press('PageUp');
			await arrowsOn(page, 3, 3);
		},
		{ ...PHONE, home: THREE }
	));

// da_5ysq837x: the date bubble's touch area took it.
for (const width of [320, 375])
	test(`at ${width}: a tap at the middle of either triangle is its arrow's, not the date bubble's beside it`, () =>
		withApp(
			async ({ page }) => {
				await page.evaluate(() => localStorage.setItem('datum.layout.wrap.v1', 'on'));
				await page.reload();
				await arrowsOn(page, 1, 3);
				const hit = await page.locator('nav.root-bar .turn svg').evaluateAll((all) =>
					all.map((svg) => {
						const r = svg.getBoundingClientRect();
						return document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)?.closest('button')?.ariaLabel;
					})
				);
				assert.deepEqual(hit, [PREV, NEXT]);
			},
			{ ...PHONE, viewport: { width, height: 812 }, resize: true, home: THREE }
		));

test('one page has no arrows, wrapping or not', () =>
	withApp(
		async ({ page }) => {
			for (const wrap of ['off', 'on']) {
				await page.evaluate((w) => localStorage.setItem('datum.layout.wrap.v1', w), wrap);
				await page.reload();
				await page.locator('nav.root-bar[aria-busy="false"] .opener').waitFor();
				assert.equal(await page.locator('nav.root-bar .turn').count(), 0);
			}
		},
		{ ...PHONE, home: FIVE }
	));

test('a phone on its side has them at the top corners of the rail', () =>
	withApp(
		async ({ page }) => {
			await page.locator('nav.root-bar.rail .turn').waitFor();
			const next = page.getByRole('button', { name: NEXT });
			assert.ok((await next.boundingBox()).height >= 44);
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/arrows-rail.png` });
			const first = await bar(page);
			await tapArrow(page, NEXT);
			await until(() => bar(page), (b) => b.join() !== first.join());
			await page.getByRole('button', { name: PREV }).waitFor();
		},
		{ ...PHONE, viewport: { width: 844, height: 390 }, resize: true, home: THREE }
	));

/** `name`'s tab picked up, by a finger or a mouse, to be moved to a point and let go. */
async function pickUp(page, name, touch) {
	const box = await page.locator(`nav.root-bar .tabs:not(.passing) [data-layout="${name}"]`).boundingBox();
	let [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
	const cdp = await page.context().newCDPSession(page);
	const send = (type) =>
		touch
			? cdp.send('Input.dispatchTouchEvent', { type: { down: 'touchStart', move: 'touchMove', up: 'touchEnd' }[type], touchPoints: type === 'up' ? [] : [{ x, y }] })
			: type === 'move' ? page.mouse.move(x, y) : page.mouse[type]();
	if (!touch) await page.mouse.move(x, y);
	await send('down');
	await page.locator(`nav.root-bar [data-layout="${name}"][data-dragging]`).waitFor();
	return {
		async to(x1, y1) {
			const [x0, y0] = [x, y];
			for (let i = 1; i <= 8; i++) {
				[x, y] = [x0 + ((x1 - x0) * i) / 8, y0 + ((y1 - y0) * i) / 8];
				await send('move');
			}
		},
		off: () => send('up')
	};
}

/** Eight tabs: six, then two and the «+». */
const EIGHT = { names: [...HOME.names, 'docs'], active: 2, temp: null };

// da_h0gdlb52, vividn, 2026-12-24: «dragging root tabs to the edges should switch to the next page over if it is there
// so that the tabs don't get stuck on their tab page».
for (const [where, opts, touch] of [
	['at a phone’s foot', PHONE, true],
	['down the rail', { viewport: { width: 1280, height: 480 } }, false]
])
	test(`${where}, a tab held at the bar's end turns the page and is dropped there, and back again`, () =>
		withApp(
			async (app) => {
				const { page, errors } = app;
				/** The page's tabs, down the rail or across. */
				const tabs = () =>
					page.locator('nav.root-bar .tabs:not(.passing) [role="tab"]').evaluateAll(
						(all, side) => all.sort((a, b) => a.getBoundingClientRect()[side] - b.getBoundingClientRect()[side]).map((t) => t.dataset.layout),
						touch ? 'left' : 'top'
					);
				const shows = (names) => until(tabs, (now) => now.join() === names.join());
				const dot = (n) => page.locator(`nav.root-bar .dot.on[aria-label^="page ${n} of"]`).waitFor();
				const settled = () => until(() => page.locator('nav.root-bar [data-lifted]').count(), (n) => n === 0);
				await until(tabs, (now) => now.length >= 4);
				const one = await tabs();
				const two = EIGHT.names.slice(one.length);
				assert.ok(two.length >= 2 && two.length < one.length, `the pages are ${one} and ${two}`);
				const ends = await page.locator('nav.root-bar .tabs').evaluate((strip) => {
					const all = [...strip.children].map((t) => t.getBoundingClientRect());
					const mid = (r) => [r.left + r.width / 2, r.top + r.height / 2];
					return [mid(all[0]), mid(all.at(-1))];
				});
				const [first, last] = touch ? [[ends[0][0] - 8, ends[0][1]], [ends[1][0] + 8, ends[1][1]]] : [[ends[0][0], ends[0][1] - 8], [ends[1][0], ends[1][1] + 8]];
				const [moved, ...rest] = one;

				// Given up on page two, it is back in its place on page one.
				let held = await pickUp(page, moved, touch);
				await held.to(...last);
				await dot(2);
				await page.evaluate(() => dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true })));
				await dot(1);
				await held.off();
				await shows(one);
				await settled();

				// On to page two, where the far end turns nothing, though pages wrap; let go there, at its last place.
				held = await pickUp(page, moved, touch);
				await held.to(...last);
				await dot(2);
				if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/carried-${touch ? 'phone' : 'rail'}.png` });
				await page.waitForTimeout(1500);
				await dot(2);
				await held.off();
				const there = [...two.slice(1), moved];
				await shows(there);
				await settled();
				await dot(2);
				assert.equal(await page.locator('[role="menu"]').count(), 0);
				await app.reload();
				await dot(1);
				await shows([...rest, two[0]]);
				await page.locator('nav.root-bar .dot').nth(1).click();
				await shows(there);

				// And back to page one, at its first place.
				held = await pickUp(page, moved, touch);
				await held.to(...first);
				await dot(1);
				await held.off();
				await shows(one);
				await settled();
				await app.reload();
				await shows(one);
				assert.deepEqual(errors, []);
			},
			{ ...opts, home: EIGHT, prepare: (context) => context.addInitScript(() => localStorage.setItem('datum.layout.wrap.v1', 'on')) }
		));

test('the temporary tab held at the end goes to a page of the «+» alone and is kept there; another tab does not', () =>
	withApp(
		async ({ page, errors }) => {
			await page.evaluate(() => window.datum.shell.openPlace('docs'));
			await page.locator('nav.root-bar [data-layout="docs"][aria-selected="true"]').waitFor();
			await until(() => bar(page), (b) => b.join() === [...FIRST.slice(0, 3), 'docs', ...FIRST.slice(3)].join());
			const box = await page.locator('nav.root-bar').boundingBox();
			const end = [box.x + box.width - 8, box.y + 20];
			let held = await pickUp(page, 'welcome', true);
			await held.to(...end);
			await page.waitForTimeout(1500);
			await page.locator('nav.root-bar .dot.on[aria-label="page 1 of 2"]').waitFor();
			await held.off();
			await until(() => page.locator('nav.root-bar [data-lifted]').count(), (n) => n === 0);
			held = await pickUp(page, 'docs', true);
			await held.to(...end);
			await page.locator('nav.root-bar .dot.on[aria-label="page 2 of 2"]').waitFor();
			await held.off();
			await until(() => bar(page), (b) => b.join() === 'docs,+');
			assert.equal(await page.locator('nav.root-bar .tab.temp').count(), 0);
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, home: { names: FIRST, active: 0, temp: null } }
	));

// The ✕ is da_rdhya8ik's: over on another page it closes the tab that is up, not the one in its place on the first.
test('a tab taken over to the next page and let go on the ✕ there is the one closed', () =>
	withApp(
		async ({ page, errors }) => {
			await until(() => bar(page), (b) => b.join() === FIRST.join());
			const box = await page.locator('nav.root-bar').boundingBox();
			const slot = await page.locator('nav.root-bar .opener').boundingBox();
			const y = slot.y + slot.height / 2;
			const held = await pickUp(page, 'fieldlist', true);
			await held.to(box.x + box.width - 8, y);
			await page.locator('nav.root-bar .dot.on[aria-label="page 2 of 2"]').waitFor();
			await held.to(slot.x + slot.width / 2, y);
			await page.locator('nav.root-bar .closer.over').waitFor();
			await held.off();
			const left = EIGHT.names.filter((name) => name !== 'fieldlist');
			await until(() => page.evaluate(() => window.datum.layout.current().root.tabs.map((t) => t.layout)), (now) => now.join() === left.join());
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, home: EIGHT }
	));

// da_863v18k2, vividn, 2026-12-28: «the "x" section in the middle should be exactly the same size as a tempoary tab is …
// It should also be behind the dragged tab. when the dragged tab is over it, turn it semi transparent … also collapse the
// surrounding tabs, so that the root tab bar is updated to how it will look like after that tab is removed (including a
// tab from the next page coming on to this page)».
for (const [where, opts, touch] of [
	['at a phone’s foot', PHONE, true],
	['down the rail', { viewport: { width: 1280, height: 480 } }, false]
])
	for (const slot of ['⋯', 'docs'])
		test(`${where}, the ✕ over «${slot}» is a temporary tab's size under the tab that is up, which over it is see-through, the bar as after the close`, () =>
			withApp(
				async ({ page, errors }) => {
					const nav = page.locator('nav.root-bar');
					/** Where each tab but the one that is up stands, the «+» and the «⋯» too. */
					const stands = () =>
						nav.evaluate((nav) =>
							[...nav.querySelectorAll('.tab:not([data-lifted]), .opener')]
								.map((t) => [t.dataset.layout ?? (t.matches('.opener') ? '⋯' : '+'), t.getBoundingClientRect()])
								.map(([name, r]) => [name, Math.round(r.left), Math.round(r.top)])
								.sort((a, b) => a[1] - b[1] || a[2] - b[2])
						);
					/** The same, once ten frames have moved none of them. */
					const rest = async () => {
						let was;
						return until(
							async () => {
								const now = await stands();
								const still = JSON.stringify(now) === was;
								was = JSON.stringify(now);
								await page.evaluate(async () => {
									for (let i = 0; i < 10; i++) await new Promise(requestAnimationFrame);
								});
								return still && now;
							},
							(now) => now
						);
					};
					/** A box, and its dotted outline's. */
					const sized = (selector, outline) =>
						nav.locator(selector).evaluate((e, outline) => {
							const of = outline === '::after' ? getComputedStyle(e, outline) : getComputedStyle(e.querySelector(outline));
							const { left, top, width, height } = e.getBoundingClientRect();
							return [left, top, width, height, parseFloat(of.width), parseFloat(of.height)].map((n) => Math.round(n * 10) / 10);
						}, outline);

					await page.evaluate(() => window.datum.shell.open('docs'));
					const temp = await sized('.temp', '::after');
					if (slot === '⋯') {
						await page.evaluate(() => window.datum.shell.close(window.datum.layout.current().root.tabs.findIndex((t) => t.temp)));
						await nav.locator('.opener').waitFor();
					}
					const before = await rest();
					const [first, moved, ...others] = before.map(([name]) => name).filter((name) => name !== slot);
					const next = HOME.names[before.length - 1];
					assert.ok(next, `no next page: ${before}`);

					const opacity = () => nav.locator('[data-dragging]').evaluate((t) => Number(getComputedStyle(t).opacity));
					const home = await nav.locator(`[data-layout="${moved}"]`).boundingBox();
					const [x, y] = [temp[0] + temp[2] / 2, temp[1] + temp[3] / 2];
					const held = await pickUp(page, moved, touch);
					// A mouse's drag begins as it moves.
					await held.to(home.x + home.width / 2, home.y + home.height / 2 + 8);
					await nav.locator('.closer:not(.over)').waitFor();
					assert.deepEqual(await sized('.closer', 'span'), temp, 'the ✕ is not a temporary tab’s size');
					assert.equal(await opacity(), 1);
					const apart = await rest();

					await held.to(x, y);
					await nav.locator('.closer.over').waitFor();
					assert.ok((await opacity()) < 1, 'the tab over the ✕ hides it');
					assert.deepEqual(await sized('.closer', 'span'), temp, 'the ✕ moved or grew');
					assert.equal(
						await nav.evaluate((nav, [x, y]) => {
							// It takes no pointer: asked as if it did.
							nav.querySelector('.closer').style.pointerEvents = 'auto';
							return document.elementsFromPoint(x, y).map((e) => e.closest('[data-dragging], .closer')).find(Boolean).dataset.layout;
						}, [x, y]),
						moved,
						'the ✕ is over the tab'
					);
					const over = await rest();
					assert.deepEqual(over.map(([name]) => name).filter((name) => name !== slot), [first, ...others, next]);
					if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/closer-${touch ? 'phone' : 'rail'}-${slot === '⋯' ? 'none' : 'temp'}.png` });

					// Off it, back at its own place, the others are where they were.
					await held.to(home.x + home.width / 2, home.y + home.height / 2);
					await nav.locator('.closer:not(.over)').waitFor();
					assert.equal(await opacity(), 1);
					assert.deepEqual(await rest(), apart);

					await held.to(x, y);
					await nav.locator('.closer.over').waitFor();
					await held.off();
					await nav.locator('[data-lifted]').waitFor({ state: 'detached' });
					assert.deepEqual(await rest(), over, 'the bar over the ✕ was not the bar after the close');
					assert.deepEqual(errors, []);
				},
				{ ...opts, home: HOME }
			));
