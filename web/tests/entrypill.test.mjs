// The bar's entry pill, in a browser (da_z5tzbnl4): its ref on a stub, a
// picture of the entry in its states' own colors, and its field, state and
// time; several entries are one pill with no picture.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp } from './support/app.mjs';
import { along, widgetPane } from './support/layout.mjs';

before(startApp);
after(stopApp);

const PILL = '.prompt-bar .pill.hid';
const SEED = [
	'setup coffee --kind moment',
	'setup sleep --kind on/off',
	'setup activity --kind change',
	'setup run --kind on/off',
	'on sleep -y -t 01:00',
	'off sleep -y -t 07:00',
	'moment coffee -y -t 08:12',
	'change activity work -y -t 09:00',
	'moment coffee -y -t 10:40',
	'change activity lunch -y -t 12:30',
	'moment coffee -y -t 15:05',
	'on run 90m -y -t 15:30'
];
/** A page with no Collect, whose card reads the selected entries too. */
const NO_COLLECT = JSON.stringify(along('column', widgetPane('tail', 'tail'), widgetPane('note', 'welcome')));

for (const [screen, viewport] of Object.entries({ desktop: { width: 1280, height: 900 }, phone: { width: 390, height: 844 } })) {
	const shared = sharedApp({ viewport });
	const seeded = (fn, draft) =>
		shared.solo(async (app) => {
			for (const line of SEED) assert.equal((await app.runLine(line)).code, 0, line);
			const { rows } = JSON.parse((await app.runLine('tail --json -n 100')).stdout);
			const colors = Object.fromEntries(
				JSON.parse((await app.runLine('fields --json')).stdout).map((f) => [f.field, { field: f.color, ...f.state_colors }])
			);
			/** The hid of the entry of `field` at `clock`. */
			const at = (field, clock) => rows.find((r) => r.field === field && r.time.slice(11, 16) === clock).hid;
			await fn(app, at, colors);
			assert.deepEqual(app.errors, []);
		}, draft);

	/** Select `hids` and read the pill once its words are there. */
	async function pillOf(page, hids) {
		await page.evaluate((text) => window.datum.bar.setPills([{ id: 'hid', kind: 'hid', text }]), hids.join(','));
		await page.waitForFunction(
			([pill, n]) =>
				document.querySelector(`${pill} .said`) &&
				document.querySelectorAll(`${pill} .label`).length === n &&
				[...document.querySelectorAll(`${pill} .label`)].every((l) => l.textContent.startsWith('_')),
			[PILL, hids.length]
		);
		return page.locator(PILL).evaluate((p) => {
			const box = (el) => el && el.getBoundingClientRect();
			const picture = p.querySelector('.window');
			const row = box(p.closest('.section.input'));
			return {
				stub: [...p.querySelectorAll('.label, .comma')].map((e) => e.textContent).join(''),
				refColors: [...p.querySelectorAll('.label')].map((l) => l.style.color),
				height: box(p).height,
				inRow: box(p).top >= row.top && box(p).bottom <= row.bottom,
				window: picture && box(picture).height,
				blocks: picture ? [...picture.querySelectorAll('rect, circle')].map((r) => [r.localName, r.getAttribute('fill')]) : null,
				tick: !!picture?.querySelector('.tick'),
				/** Which side of the tick the first block is on. */
				side: picture?.querySelector('rect') && Number(picture.querySelector('rect').getAttribute('x')) < 32 ? 'before' : 'after',
				fill: p.style.getPropertyValue('--pill'),
				words: p.querySelector('.said > span').textContent,
				when: p.querySelector('.when').textContent
			};
		});
	}

	describe(screen, () => {
		test('one entry: its ref, a picture 40px tall in a pill of 48 in the states’ own colors, and its words, for each kind', async () => {
			await seeded(async ({ page }, at, colors) => {
				const { coffee, sleep, activity, run } = colors;
				assert.notEqual(activity.work, activity.lunch);
				const cases = [
					['coffee', '15:05', { blocks: [['circle', coffee.field]], tick: false, words: 'coffee', when: '15:05' }],
					['sleep', '01:00', { blocks: [['rect', sleep.field]], tick: true, side: 'after', words: 'sleep on', when: '01:00' }],
					['sleep', '07:00', { blocks: [['rect', sleep.field]], tick: true, side: 'before', words: 'sleep off', when: '07:00' }],
					[
						'activity',
						'12:30',
						{ blocks: [['rect', activity.work], ['rect', activity.lunch]], tick: true, words: 'activity lunch', when: 'from work · 12:30' }
					],
					['run', '15:30', { blocks: [['rect', run.field]], tick: true, words: 'run on', when: '15:30  ←90m' }]
				];
				const refs = JSON.parse((await page.evaluate(() => window.datum.runQuiet(['ids', '--ref', '--json']))).stdout);
				for (const [field, clock, want] of cases) {
					const hid = at(field, clock);
					const seen = await pillOf(page, [hid]);
					const stub = Object.keys(refs).find((r) => refs[r] === hid);
					const all = { ...want, stub, height: 48, window: 40, inRow: true, fill: colors[field].field };
					assert.deepEqual(Object.fromEntries(Object.keys(all).map((k) => [k, seen[k]])), all, `${field} ${clock}`);
				}
			});
		});

		test('several entries: one pill, their refs in their own fields’ colors, no picture', async () => {
			await seeded(async ({ page }, at, colors) => {
				const { rgb } = await page.evaluate((colors) => {
					const probe = document.createElement('i');
					const as = (c) => ((probe.style.color = c), probe.style.color);
					return { rgb: Object.fromEntries(Object.entries(colors).map(([f, c]) => [f, as(c.field)])) };
				}, colors);
				const three = await pillOf(page, [at('run', '15:30'), at('coffee', '15:05'), at('activity', '12:30')]);
				assert.equal(await page.locator(PILL).count(), 1);
				assert.deepEqual(
					[three.stub, three.blocks, three.words, three.when, three.fill, three.height],
					['_1, _2, _3', null, 'run, coffee, activity', '12:30 – 15:30', 'var(--ink)', 48]
				);
				assert.deepEqual(three.refColors, [rgb.run, rgb.coffee, rgb.activity]);

				const cups = await pillOf(page, [at('coffee', '08:12'), at('coffee', '10:40'), at('coffee', '15:05')]);
				assert.deepEqual([cups.blocks, cups.words, cups.when, cups.fill], [null, 'coffee ×3', '08:12, 10:40, 15:05', colors.coffee.field]);

				// A ref drops its own entry; the words take the pill away.
				await page.locator(`${PILL} button.remove`).first().click();
				await page.waitForFunction((p) => document.querySelector(`${p} b`)?.textContent === 'coffee ×2', PILL);
				await page.locator(`${PILL} .said`).click();
				await page.locator(PILL).waitFor({ state: 'detached' });
			});
		});

		const leavesLast = (draft) =>
			seeded(async ({ page }, at) => {
				const last = () => page.evaluate(() => window.datum.runQuiet(['get', '_LAST::hid'])).then((r) => r.stdout.trim());
				const was = await last();
				const other = at('coffee', '08:12');
				assert.notEqual(was, other);
				await pillOf(page, [other]);
				if (draft) assert.equal(await page.locator('[data-card]').count(), 0);
				else await page.locator('[data-card]').first().waitFor();
				assert.equal(await last(), was);
			}, draft);
		test('reading an entry for its pill leaves `_LAST` where it was', () => leavesLast(NO_COLLECT));
		test('and so does selecting it with Collect up', { todo: 'Collect’s card reads its entries with a `get` that moves `_LAST`' }, () => leavesLast());
	});
}
