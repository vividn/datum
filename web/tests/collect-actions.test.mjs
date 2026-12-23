// A field's actions in collect (da_l7v7psqb). vividn, 2026-12-15: «so for buttons in the collect widget: primary
// collect action (e.g. moment), properites, flag, remark, analyze», and of a change field: «if you long press on a
// state, then the right column of the widget becomes a column of viable action buttons, while still allowing space
// for states for selecting multiple». A moment field opened (a hold: the other mode's tap) has them at once; a change
// field once a hold on a state begins multi-select. What does not fit goes under ⋯, and a read-only copy is offered
// no write.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { drawnLine } from './support/bar.mjs';
import { along, widgetPane } from './support/layout.mjs';
import { nativeCopy, pairWith, relayed, startRelay, withWallClock } from './support/sync.mjs';
import { until } from './support/until.mjs';

let relay;
before(async () => {
	await startApp();
	relay = await startRelay();
});
after(async () => {
	await relay?.stop();
	await stopApp();
});

/** The CLI over collect, as collect-open's. */
const PAGE = JSON.stringify(along('column', widgetPane('repl', 'cli'), widgetPane('bar', 'widgetbar')));
const VIEW = 'section[data-pane="bar"] .bar';
const ACTS = `${VIEW} [data-actions]`;
const SEED = [
	['setup', 'coffee', '--kind', 'moment'],
	['setup', 'mood', '--kind', 'change', '--states', 'good,bad']
];
const ALL = ['moment', 'properties', 'flag', 'remark', 'analyze'];

const drawn = (page) => page.locator(`${ACTS} [data-action]`).evaluateAll((bs) => bs.map((b) => b.dataset.action));
const front = (page) => page.evaluate(() => window.datum.layout.current().root.tabs[window.datum.layout.current().root.active].layout);
/** `place` in front: its tab on a phone, its sheet on a desktop. */
const cameTo = (page, place) =>
	until(async () => (await front(page)) === place || (await page.locator(`dialog.sheet[open][data-place="${place}"]`).count()) > 0, Boolean);

/** The fields seeded, and collect told to read them again. */
async function seed(app) {
	for (const argv of SEED) assert.equal((await app.run(argv)).code, 0, argv.join(' '));
	await app.redraw();
	await app.page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
}

/** `fn` with the app seeded and laid out, collect at rest. */
async function seeded(fn, options = {}) {
	await withApp(
		async (app) => {
			await app.solo(PAGE);
			await seed(app);
			await app.page.locator(`${VIEW} [data-field="coffee"]`).waitFor();
			await app.idle();
			await fn(app);
		},
		{ clock: todayAt(15), ...options }
	);
}

/** coffee held open: a moment's tap logs, so the hold is the open (da-z45a6). */
async function openCoffee(page) {
	await page.locator(`${VIEW} [data-field="coffee"]`).click({ button: 'right' });
	await page.locator(`${ACTS}[data-actions="coffee"]`).waitFor();
}

test('a moment field opened: moment filled, then properties, flag, remark, analyze, each doing what it says', async () => {
	await seeded(async (app) => {
		const { page } = app;
		await openCoffee(page);
		assert.deepEqual(await drawn(page), ALL);
		const fill = (a) => page.locator(`${ACTS} [data-action="${a}"]`).evaluate((b) => getComputedStyle(b).backgroundColor);
		assert.notEqual(await fill('moment'), await fill('flag'), 'the primary is filled as the others are');
		const box = (a) => page.locator(`${ACTS} [data-action="${a}"]`).boundingBox();
		const [m, f] = [await box('moment'), await box('flag')];
		assert.deepEqual([m.width, m.height], [f.width, f.height], 'all one size');

		const seen = await app.spyOnRunner();
		const writes = async () => (await seen()).filter((a) => !a.includes('--dry-run') && ['moment', 'coffee', 'flag'].includes(a[0]));
		await page.locator(`${ACTS} [data-action="moment"]`).click();
		await until(async () => JSON.parse((await app.run(['tail', 'coffee', '--json'])).stdout).rows?.length, (n) => n === 1);
		await page.locator(ACTS).waitFor({ state: 'detached' });

		await openCoffee(page);
		await page.locator(`${ACTS} [data-action="flag"]`).click();
		await until(writes, (w) => w.some((a) => a[0] === 'flag' && a.includes('coffee')));
		await page.locator(ACTS).waitFor({ state: 'detached' });

		await openCoffee(page);
		await page.locator(`${ACTS} [data-action="remark"]`).click();
		await until(() => drawnLine(page), (l) => /^remark coffee\b/.test(l.join(" ").trim()));
		await page.keyboard.press('Escape');

		await openCoffee(page);
		await page.locator(`${ACTS} [data-action="properties"]`).click();
		await cameTo(page, 'fieldlist');
		await page.locator('[data-field-page="coffee"]').waitFor();
		await page.locator('dialog.sheet[open] .sheet-head button.close').click();
		await page.locator('dialog.sheet[open]').waitFor({ state: 'detached' });

		// The pill «properties» set stays, and it is the Fields page's (da_69ufnlrt): collect is still on coffee.
		await page.locator(`${ACTS}[data-actions="coffee"]`).waitFor();
		await page.locator(`${ACTS} [data-action="analyze"]`).click();
		await cameTo(page, 'analyze');
		await until(() => page.locator('.prompt-bar .pill.field .label').innerText(), (t) => t === 'coffee');
		assert.deepEqual(app.errors, []);
	});
});

/** Each action's shape (da_gmuc22iu): a circle, its name beneath it and centered on it, at the page's size. */
const shapes = (page) =>
	page.locator(`${ACTS} [data-action], ${ACTS} [data-actions-more]`).evaluateAll((bs) =>
		bs.map((b) => {
			const r = b.getBoundingClientRect();
			const n = b.querySelector('.name')?.getBoundingClientRect();
			return {
				action: b.dataset.action ?? 'more',
				round: Math.abs(r.width - r.height) < 1 && getComputedStyle(b).borderRadius === '50%',
				under: !!n && n.top >= r.bottom - 1 && Math.abs(n.left + n.width / 2 - (r.left + r.width / 2)) < 1,
				named: n ? b.querySelector('.name').textContent : null
			};
		})
	);

for (const viewport of [{ width: 360, height: 740 }, { width: 1280, height: 800 }])
	test(`at ${viewport.width}px each action is a circle with its name beneath, as the commands widget's`, async () => {
		await seeded(
			async (app) => {
				await openCoffee(app.page);
				for (const s of await shapes(app.page)) assert.deepEqual(s, { action: s.action, round: true, under: true, named: s.action }, JSON.stringify(s));
				assert.deepEqual(app.errors, []);
			},
			{ viewport }
		);
	});

test('a change field: no column until a hold on a state; then change logs the states gathered, and the last one out ends it', async () => {
	await seeded(async (app) => {
		const { page } = app;
		await page.locator(`${VIEW} [data-field="mood"]`).click();
		await page.locator(`${VIEW} [data-state="good"]`).waitFor();
		assert.equal(await page.locator(ACTS).count(), 0, 'a column before any hold');

		await page.locator(`${VIEW} [data-state="good"]`).click({ button: 'right' });
		await page.locator(`${ACTS}[data-actions="mood"]`).waitFor();
		assert.deepEqual(await drawn(page), ['change', ...ALL.slice(1)]);
		await page.locator(`${VIEW} [data-state="good"]`).click();
		await page.locator(ACTS).waitFor({ state: 'detached' });

		await page.locator(`${VIEW} [data-state="good"]`).click({ button: 'right' });
		await page.locator(`${VIEW} [data-state="bad"]`).click();
		await page.locator(`${ACTS} [data-action="change"]`).click();
		const last = async () => JSON.parse((await app.run(['tail', 'mood', '-n', '1', '--json'])).stdout).rows?.[0]?.state;
		await until(last, (s) => JSON.stringify(s) === '["good","bad"]');
		await page.locator(ACTS).waitFor({ state: 'detached' });

		// flag, from multi-select: the states chosen are no part of it.
		await page.locator(`${VIEW} [data-field="mood"]`).click();
		await page.locator(`${VIEW} [data-state="good"]`).click({ button: 'right' });
		const seen = await app.spyOnRunner();
		await page.locator(`${ACTS} [data-action="flag"]`).click();
		await until(seen, (all) => all.some((a) => a[0] === 'flag'));
		const flag = (await seen()).find((a) => a[0] === 'flag');
		assert.deepEqual(flag.filter((w) => !w.startsWith('-')), ['flag', 'mood'], flag.join(' '));
		assert.deepEqual(app.errors, []);
	});
});

test('a short pane: what does not fit is under ⋯, and runs from there', async () => {
	await seeded(
		async (app) => {
			const { page } = app;
			await openCoffee(page);
			const more = page.locator(`${ACTS} [data-actions-more]`);
			await more.waitFor();
			const shown = await drawn(page);
			assert.ok(shown.length < ALL.length, `all of them drawn: ${shown}`);
			assert.equal(shown[0], 'moment', 'the primary is not the one put away');
			await more.click();
			const under = await page.locator(`${ACTS} [role="menu"] [data-action]`).evaluateAll((bs) => bs.map((b) => b.dataset.action));
			assert.deepEqual([...shown.filter((a) => !under.includes(a)), ...under], ALL);
			await page.locator(`${ACTS} [role="menu"] [data-action="analyze"]`).click();
			await cameTo(page, 'analyze');
			assert.deepEqual(app.errors, []);
		},
		{ viewport: { width: 900, height: 380 } }
	);
});

test('a read-only copy draws no write: properties and analyze alone, and get and history for an entry', async () => {
	const native = await nativeCopy(relay);
	try {
		await withWallClock(
			async (app) => {
				const { page } = app;
				await app.solo(PAGE);
				assert.equal((await pairWith(app, native)).verified, true);
				await seed(app);
				assert.equal((await app.run(['moment', 'coffee'])).code, 0);
				const me = JSON.parse((await app.run(['sync', 'status', '--json'])).stdout).this.endpoint;
				assert.equal((await app.run(['sync', 'chain', 'role', me, 'reader'])).code, 0);
				await app.reload();
				await page.locator(`${VIEW} [data-field="coffee"]`).waitFor();
				await app.idle();
				await openCoffee(page);
				await until(() => drawn(page), (d) => d.length === 2);
				assert.deepEqual(await drawn(page), ['properties', 'analyze']);
				const [{ hid }] = JSON.parse((await app.run(['tail', 'coffee', '--json'])).stdout).rows;
				await page.evaluate((text) => window.datum.bar.setPills([{ id: 'hid', kind: 'hid', text }]), hid);
				const does = page.locator(`${VIEW} [data-entry-commands] button`);
				await does.first().waitFor();
				assert.deepEqual(await does.evaluateAll((bs) => bs.map((b) => b.dataset.command)), ['get', 'history']);
			},
			{ prepare: relayed(relay) }
		);
	} finally {
		await native.close();
	}
});
