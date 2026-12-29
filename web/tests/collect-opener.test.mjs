// Collect's views wear the pill that opened them (da-dswuc). vividn,
// 2026-11-10: «Show the pill that is creating that view right now (like field
// or hid), with an x on it. then in the state selection view, you don't need
// to display both back and a field indicator, just the field pill. 2 birds»,
// and «yes, tapping the pill anywhere closes it». A field's is the bar's segment
// since da_37iind1m, with no ×.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { PHONE } from './support/layout.mjs';

before(startApp);
after(stopApp);

const VIEW = 'section.pane[data-title="collect"] .bar .collect';
const HEAD = `${VIEW} [data-role="head"]`;
const ENTRY = `${VIEW}[data-entry]`;
const SEED = ['setup mood --verb switch --states good,bad', 'switch mood good -y -t 12:00', 'switch mood bad -y -t 13:00'];
const SCREENS = {
	desktop: { clock: todayAt(15) },
	phone: { ...PHONE, home: ON_COLLECT, clock: todayAt(15) }
};

async function seeded(app) {
	for (const line of SEED) assert.equal((await app.runLine(line)).code, 0, line);
	await app.reload();
	await app.page.locator(`${VIEW} [data-field="mood"]`).waitFor();
	await app.idle();
}

/** The pill at `where` as a reader sees it: its kind, its words, whether it has its × and a lock, and its fill. */
const look = (page, where) =>
	page.locator(where).evaluate((p) => ({
		kind: [...p.classList].find((c) => c !== 'pill'),
		words: [...p.querySelectorAll('.label')].map((l) => l.innerText).join(' '),
		x: !!p.querySelector('.x'),
		lock: !!p.querySelector('.lock'),
		fill: getComputedStyle(p).getPropertyValue('--pill')
	}));

for (const [screen, options] of Object.entries(SCREENS)) {
	describe(screen, () => {
		const press = (locator) => (screen === 'phone' ? locator.tap() : locator.click());

		test("a field's view stands under the field's segment with no ×, no back and no name beside it; a press on its word or beside it closes it", async () => {
			await withApp(async (app) => {
				const { page } = app;
				await seeded(app);
				for (const part of ['.label', 'button']) {
					// Pressed where it stands: the rows pan sideways.
					await page.locator(`${VIEW} [data-field="mood"]`).dispatchEvent('click');
					await page.locator(`${VIEW} [data-state="good"]`).waitFor();
					const pill = `${HEAD} .pill.field`;
					const [here, bar] = await Promise.all([look(page, pill), look(page, '.prompt-bar .pill.field')]);
					assert.deepEqual({ ...here, fill: undefined }, { kind: 'field', words: 'mood', x: false, lock: false, fill: undefined });
					assert.equal(here.fill, bar.fill, "drawn in the bar's field pill's color");
					// Back and the field's name are the pill now, and off is a state (da-qryu8): the head holds no other button.
					const others = await page.locator(HEAD).evaluate((h) => [...h.querySelectorAll('button')].filter((b) => !b.closest('.pill')).length);
					assert.equal(others, 0, 'a button beside the pill');
					assert.equal(await page.locator(`${HEAD} .name`).count(), 0, "the field's name is still drawn beside its pill");
					assert.ok(!(await page.locator(HEAD).innerText()).includes('back'), 'back is still drawn');

					await press(page.locator(`${pill} ${part}`));
					await page.locator(`${VIEW} [data-field="mood"]`).waitFor();
					assert.equal(await page.locator(`${VIEW} [data-state]`).count(), 0, `${part}: the states stayed`);
					assert.equal(await page.locator('.prompt-bar .pill.field:not([inert] *)').count(), 0, `${part}: the bar's field pill stayed`);
				}
				assert.deepEqual(app.errors, []);
			}, options);
		});

		test("an entry's view stands under its hid pill with its ×, no back; a press on its word or its × closes it", async () => {
			await withApp(async (app) => {
				const { page } = app;
				await seeded(app);
				const [{ hid }] = JSON.parse((await app.runLine('tail mood -n 1 --json')).stdout).rows;
				for (const part of ['.label', '.x']) {
					await page.evaluate((h) => window.datum.bar.setPills([{ id: 'hid', kind: 'hid', text: h }]), hid);
					await page.locator(`${ENTRY} [data-card]`).waitFor();
					const pill = `${ENTRY} .head .pill`;
					const [here, bar] = await Promise.all([look(page, pill), look(page, '.prompt-bar .pill.hid')]);
					assert.deepEqual(here, { ...bar, x: true }, "the bar's hid pill, with a × of its own");
					assert.equal(here.kind, 'hid');
					assert.ok(here.x, 'no ×');
					await page.locator(`${pill} .said`).waitFor();
					const past = await page.locator(`${pill} .x`).evaluate((x) => x.getBoundingClientRect().right - x.closest('[data-entry]').getBoundingClientRect().right);
					assert.ok(past <= 0, `the × is ${past}px past the card`);
					assert.equal(await page.locator(`${ENTRY} .head button:not(.pill button)`).count(), 0, 'a button beside the pill');
					assert.ok(!(await page.locator(`${ENTRY} .head`).innerText()).includes('back'), 'back is still drawn');

					await press(page.locator(`${pill} ${part}`));
					await page.locator(`${VIEW} [data-field="mood"]`).waitFor();
					assert.equal(await page.locator(ENTRY).count(), 0, `${part}: the entry stayed`);
					assert.equal(await page.locator('.prompt-bar .pill.hid').count(), 0, `${part}: the bar's hid pill stayed`);
				}
				assert.deepEqual(app.errors, []);
			}, options);
		});

		// da_rj11gztd: the entry makes the field pill context, and the state went alone: `change good`, a new field turned on.
		test('a state tapped with an entry still selected changes its field, and makes no field of its name', async () => {
			await withApp(async (app) => {
				const { page } = app;
				await seeded(app);
				const [{ hid }] = JSON.parse((await app.runLine('tail mood -n 1 --json')).stdout).rows;
				await page.evaluate((h) => window.datum.bar.setPills([{ id: 'hid', kind: 'hid', text: h }]), hid);
				await page.locator(`${ENTRY} [data-card]`).waitFor();
				await press(page.locator('section.pane[data-title="collect"] [data-now-field="mood"]'));
				await press(page.locator(`${VIEW} [data-state="good"]`));
				await page.locator(`${VIEW} [data-state="good"]`).waitFor({ state: 'detached' });
				await app.idle();
				const logged = (await app.entries()).filter((e) => e.state === 'good' || e.field === 'good').map((e) => [e.field, e.state]);
				assert.deepEqual(logged, [['mood', 'good'], ['mood', 'good']]);
				assert.deepEqual(app.errors, []);
			}, options);
		});

		test('several entries’ refs stand whole in the card, side by side, and the × in view', async () => {
			await withApp(async (app) => {
				const { page } = app;
				await seeded(app);
				const { rows } = JSON.parse((await app.runLine('tail mood -n 2 --json')).stdout);
				await page.evaluate((text) => window.datum.bar.setPills([{ id: 'hid', kind: 'hid', text }]), rows.map((r) => r.hid).join(','));
				const pill = page.locator(`${ENTRY} .head .pill`);
				await pill.locator('.said').waitFor();
				const seen = await pill.evaluate((p) => {
					const box = (el) => el.getBoundingClientRect();
					const stub = [...p.querySelectorAll('.label, .comma')].map(box);
					return {
						apart: stub.every((b, i) => !i || b.left >= stub[i - 1].right - 0.5),
						past: box(p.querySelector('.x')).right - box(p.closest('[data-entry]')).right
					};
				});
				assert.ok(seen.apart, 'a ref lies over its comma');
				assert.ok(seen.past <= 0, `the × is ${seen.past}px past the card`);
				assert.deepEqual(app.errors, []);
			}, options);
		});
	});
}
