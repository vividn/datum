// The nowview's ladder is a list of PRESETS (da_z5mvgzxx), vividn, 2026-12-22, on
// the iPhone: «when you select 1h from this list, the configuration should always
// be the same. To make this work, move this major degredation to 1/5 the way
// between now and the left edge, for every selectable value in this list, the
// major degredation should match what you select», and «if you touch and hold and
// drag between these degredations, it would be nice to have the view update
// automatically as you're panning through them rather than waiting for release».
//
// By a finger, at a phone's width. Read off the picture: datum's own tick, by its
// label, against its own now-line and the window's edge.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { choiceLines, draft, swipe } from './support/layout.mjs';
import { until } from './support/until.mjs';
import { minutesOf } from './support/nowaxes.mjs';
import { PANE, TOUCH, farIs, handle, onFifth, pinch, soloNowview } from './support/nowview.mjs';

before(startApp);
after(stopApp);

const phone = (settings) => ({
	...TOUCH,
	viewport: { width: 375, height: 667 },
	clock: todayAt(12, 0),
	prepare: (context) => context.addInitScript(draft, soloNowview(settings))
});

/** The picture as drawn: its window, where the tick labelled `word` and the diamond stand, a share of the way from now to the left edge, and its relative labels. */
const drawn = (page, word) =>
	page.locator(PANE).evaluate((root, word) => {
		const svg = root.querySelector('svg.svg');
		const mid = (e) => {
			const b = e.getBoundingClientRect();
			return b.left + b.width / 2;
		};
		const left = svg.closest('.picture').getBoundingClientRect().left;
		const labels = [...svg.querySelectorAll('.tick-label')].map((l) => ({ word: l.textContent, x: mid(l.previousElementSibling), shown: getComputedStyle(l).visibility !== 'hidden' })).filter((l) => l.x >= left - 0.5);
		// Now by two of the ticks: where their times run out.
		const seconds = (w) => parseFloat(w.slice(1)) * { s: 1, m: 60, h: 3600, d: 86400 }[w.at(-1)];
		const [a, b] = [labels[0], labels.at(-1)];
		const now = b.x + (seconds(b.word) * (b.x - a.x)) / (seconds(a.word) - seconds(b.word));
		const tick = labels.find((l) => l.word === word && l.shown);
		const h = root.querySelector('.handle');
		return { labels: labels.filter((l) => l.shown).map((l) => l.word), fifth: now - (now - left) / 5, tick: tick?.x, handle: h && mid(h), says: h?.dataset.at };
	}, word);

/** Tap the diamond, turn its numbers until `step` shows and tap it; wait for its picture. */
async function pick(app, step) {
	const { page } = app;
	await handle(page).tap();
	const own = await page.locator('.nowview-wheel .notch.held').getAttribute('data-at');
	const number = own === `-${step}` ? page.locator('.nowview-wheel .notch.held') : page.locator(`.nowview-wheel .notch[data-step="${step}"]`);
	const rungs = ['30s', '1m', '2m', '5m', '10m', '15m', '20m', '30m', '1h', '2h', '3h', '6h'];
	for (let i = 0; i < 6 && !(await number.count()); i++) {
		const at = await page.locator('.nowview-wheel .notch.picked').boundingBox();
		const shown = await page.locator('.nowview-wheel .notch[data-step]').first().getAttribute('data-step');
		await swipe(page, at.x + at.width / 2, at.y + at.height / 2, 0, rungs.indexOf(step) > rungs.indexOf(shown) ? 102 : -102, 6, 16, 192);
		await page.locator('.nowview-wheel:not([data-turning])').waitFor({ state: 'attached' });
	}
	await number.tap();
	await page.locator('.nowview-wheel').waitFor({ state: 'detached' });
	await until(() => drawn(page, `-${step}`), (d) => d.says === `-${step}` && Math.abs(d.tick - d.fifth) <= 1);
	await app.idle();
	return drawn(page, `-${step}`);
}

for (const step of ['30s', '1h', '6h'])
	test(`${step} picked in two different windows, and again, is one picture: its tick a fifth of the way from now to the left edge, the diamond on it`, async () => {
		const seen = [];
		for (const history of ['30m', '3h'])
			await withApp(async (app) => {
				await handle(app.page).waitFor();
				for (const _ of [1, 2]) seen.push(await pick(app, step));
				assert.deepEqual(app.errors, []);
			}, phone({ history }));
		for (const d of seen) {
			assert.ok(Math.abs(d.tick - d.fifth) <= 1, `the tick is at ${d.tick}, a fifth of the way at ${d.fifth}: ${JSON.stringify(d)}`);
			assert.ok(Math.abs(d.handle - d.tick) <= 1, `the diamond is at ${d.handle}, its tick at ${d.tick}`);
			assert.deepEqual([d.labels, d.says], [seen[0].labels, seen[0].says]);
			assert.ok(Math.abs(d.tick - seen[0].tick) <= 1, `it stood at ${seen[0].tick}, then ${d.tick}`);
		}
	});

test('panned an hour back and off now, a pick is the picture it always is', async () => {
	await withApp(async (app) => {
		await handle(app.page).waitFor();
		const d = await pick(app, '20m');
		assert.ok(Math.abs(d.tick - d.fifth) <= 1, JSON.stringify(d));
		assert.equal(await app.page.locator(`${PANE} .nowview-now`).count(), 0, 'the pick left the window off now');
	}, phone({ history: '30m', at: '11:00' }));
});

for (const vertical of [false, true])
	test(`${vertical ? 'down' : 'across'}: away from now either way, the «now» button is the now section’s box to the pixel, and back on now so is the section`, async () => {
		await withApp(async (app) => {
			const { page } = app;
			const box = (sel) =>
				page.locator(PANE).evaluate((p, sel) => {
					const r = p.querySelector(sel)?.getBoundingClientRect();
					return r && [r.x, r.y, r.width, r.height].map(Math.round);
				}, sel);
			await page.locator(`${PANE} svg.svg rect.now-strip`).waitFor({ state: 'attached' });
			await app.idle();
			const section = await box('svg.svg rect.now-strip');
			for (const [hours, word] of [[-3, vertical ? 'now ↓' : 'now →'], [3, vertical ? 'now ↑' : 'now ←']]) {
				await page.evaluate((ms) => window.datum.cursor.set(new Date(ms)), todayAt(12 + hours, 0));
				const button = page.locator(`${PANE} .nowview-now`, { hasText: word });
				await button.waitFor();
				await app.idle();
				assert.deepEqual(await box('.nowview-now'), section, word);
				await button.tap();
				await button.waitFor({ state: 'detached' });
				await app.idle();
				assert.deepEqual(await box('svg.svg rect.now-strip'), section, `back from ${word}`);
			}
			assert.deepEqual(app.errors, []);
		}, phone({ history: '30m', orientation: vertical ? 'vertical' : 'horizontal' }));
	});

test('a drag from the «now» button pans the band as one beside it does, and is no press of it', async () => {
	await withApp(async ({ page }) => {
		const button = page.locator(`${PANE} .nowview-now`);
		await button.waitFor();
		const was = await page.locator(`${PANE} .slide`).first().evaluate((s) => s.getBoundingClientRect().left);
		const b = await button.boundingBox();
		await swipe(page, b.x + b.width / 2, b.y + b.height / 2, -60, 0);
		await until(() => page.locator(`${PANE} .handle`).getAttribute('data-at'), (at) => at !== null);
		assert.equal(await button.count(), 1, 'the drag went home');
		assert.notEqual(await page.locator(`${PANE} .slide`).first().evaluate((s) => s.getBoundingClientRect().left), was, 'the drag panned nothing');
		assert.deepEqual(await page.evaluate(() => window.datum.bar.pills()), []);
		await button.tap();
		await button.waitFor({ state: 'detached' });
	}, phone({ history: '30m', at: '09:00' }));
});

test('the diamond stands a fifth back on a preset, and on a window pinched to a length of its own', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await handle(page).waitFor();
		await app.spyOnRunner();
		await onFifth(page);
		await pinch(page, await page.locator(`${PANE} .nowview-band`).boundingBox(), 200, 130);
		const history = await until(
			() => page.evaluate(() => window.__datumSeen.filter((a) => a[0] === 'nowview').map((a) => a[a.indexOf('--history') + 1]).at(-1)),
			(h) => h && h !== '30m'
		);
		await app.idle();
		await onFifth(page);
		const m = minutesOf(history);
		assert.ok(m > 30 && ![50, 75, 100].includes(m), `pinched to ${history}`);
	}, phone({ history: '30m' }));
});

test('the clock’s axis has no handle, and a tap under where it stood selects the time there', async () => {
	await withApp(async ({ page }) => {
		await handle(page).waitFor();
		assert.deepEqual(await page.locator(`${PANE} .handle`).evaluateAll((hs) => hs.map((h) => h.dataset.axis)), ['rel']);
		const label = await page.locator(`${PANE} svg.svg .clock-label`, { hasText: '11:50' }).boundingBox();
		await page.touchscreen.tap(label.x + label.width / 2, label.y + label.height / 2);
		await until(() => page.evaluate(() => window.datum.bar.pills().map((p) => p.text)), (p) => p.length === 1 && p[0].includes('11:50'));
		assert.equal(await page.locator('.nowview-wheel').count(), 0, 'the tap opened numbers');
	}, phone({ history: '30m' }));
});

test('held and dragged through three numbers, the picture is each one’s preset before the lift, a run a step; the lift keeps the last', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await handle(page).waitFor();
		await app.idle();
		await app.spyOnRunner();
		const box = await handle(page).boundingBox();
		const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
		const cdp = await page.context().newCDPSession(page);
		const touch = (type, dy) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y: y + dy }] });
		await touch('touchStart', 0);
		// Held until the numbers open.
		await page.locator('.nowview-wheel .notch.held').waitFor();
		const steps = await page.locator('.nowview-wheel .notch[data-k]').evaluateAll((ns) => ns.filter((n) => n.dataset.k > 0).sort((a, b) => a.dataset.k - b.dataset.k).map((n) => n.dataset.step));
		const notchPx = await page.locator('.nowview-wheel').evaluate((w) => parseFloat(w.style.getPropertyValue('--notch')));
		for (let k = 1; k <= 3; k++) {
			for (const part of [0.5, 1]) await touch('touchMove', (k - 1 + part) * notchPx);
			const d = await until(() => drawn(page, `-${steps[k - 1]}`), (d) => Math.abs(d.tick - d.fifth) <= 1);
			assert.ok(Math.abs(d.tick - d.fifth) <= 1, `the finger on ${steps[k - 1]}, the picture is ${JSON.stringify(d)}`);
			assert.equal(await page.locator('.nowview-wheel').count(), 1, 'the numbers went under the finger');
		}
		const runs = () => page.evaluate(() => window.__datumSeen.filter((a) => a[0] === 'nowview').map((a) => a[a.indexOf('--history') + 1]));
		assert.equal((await runs()).length, 3, `not a run a step: ${await runs()}`);
		await touch('touchEnd', 0);
		await cdp.detach();
		await page.locator('.nowview-wheel').waitFor({ state: 'detached' });
		await app.idle();
		const d = await drawn(page, `-${steps[2]}`);
		assert.ok(d.says === `-${steps[2]}` && Math.abs(d.tick - d.fifth) <= 1, `the lift left ${JSON.stringify(d)}`);
		assert.deepEqual(app.errors, []);
	}, phone({ history: '30m' }));
});

/** A finger's touches from a point, by how far it went. */
async function fingerAt(page, x, y) {
	const cdp = await page.context().newCDPSession(page);
	const send = (type, touchPoints) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints });
	await send('touchStart', [{ x, y }]);
	return { to: (dx, dy) => send('touchMove', [{ x: x + dx, y: y + dy }]), up: () => send('touchEnd', []).then(() => cdp.detach()) };
}
const middle = async (page) => {
	const b = await handle(page).boundingBox();
	return [b.x + b.width / 2, b.y + b.height / 2];
};
/** The window the session holds, and where the picture and the diamond stand. */
const standing = async (page) => ({
	argv: await page.evaluate(() => window.__datumSeen.filter((a) => a[0] === 'nowview').at(-1).join(' ')),
	...(await drawn(page, ''))
});

test('dragged along the axis off a preset, the window keeps a length between two steps; the ladder opens on it, «current», and turned two steps and back it is as it was', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await handle(page).waitFor();
		await app.spyOnRunner();
		await pick(app, '10m');
		// On a preset there is no entry but the ladder's own.
		await handle(page).tap();
		const held = page.locator('.nowview-wheel .notch.held');
		assert.equal((await held.textContent()).trim(), '-10m');
		await handle(page).tap();
		await page.locator('.nowview-wheel').waitFor({ state: 'detached' });

		const [x, y] = await middle(page);
		const drag = await fingerAt(page, x, y);
		for (const dx of [-10, -17]) await drag.to(dx, 0);
		await drag.up();
		await until(() => standing(page), (s) => !s.argv.includes('--history 50m'));
		await app.idle();
		const was = await standing(page);
		const minutes = minutesOf(/--history (\S+)/.exec(was.argv)[1]);
		assert.ok(minutes > 25 && minutes < 50, `the drag left ${minutes}m: not between 5m's window and 10m's`);

		const at = await middle(page);
		const turn = await fingerAt(page, ...at);
		await held.waitFor();
		assert.match(await held.textContent(), /^-\d+m(\d+s)?current$/);
		assert.deepEqual(
			await page.locator('.nowview-wheel .notch[data-k="1"], .nowview-wheel .notch[data-k="-1"]').evaluateAll((ns) => ns.map((n) => n.dataset.step).sort()),
			['10m', '5m']
		);
		for (const n of [0.5, 1, 1.5, 2]) await turn.to(0, n * 34);
		await until(() => drawn(page, '-15m'), (d) => Math.abs(d.tick - d.fifth) <= 1);
		for (const n of [1.5, 1, 0.5, 0]) await turn.to(0, n * 34);
		await turn.up();
		await page.locator('.nowview-wheel').waitFor({ state: 'detached' });
		await app.idle();
		assert.deepEqual(await until(() => standing(page), (s) => s.argv === was.argv && Math.abs(s.handle - was.handle) <= 0.5), was);
		assert.deepEqual(app.errors, []);
	}, phone({ history: '30m' }));
});

test('a window saved at a step the ladder no longer has opens as it was, and the menu says it', async () => {
	for (const [history, said] of [['60m', '1h'], ['45m', '45m'], ['90m', '90m'], ['12h', '12h']])
		await withApp(async ({ page }) => {
			await farIs(page, `-${history}`);
			const checked = (await choiceLines(page, 'only', 'history')).filter((l) => l.startsWith('✓'));
			assert.deepEqual(checked, [`✓ ${said}`], history);
		}, phone({ history }));
});
