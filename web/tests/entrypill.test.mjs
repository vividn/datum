// The bar's entry pill, in a browser (da_z5tzbnl4): its ref on a stub, a
// picture of the entry in its states' own colors, its time above that and its
// duration below, and its field and state; several entries are one pill with no picture.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp } from './support/app.mjs';
import { contrast } from './support/contrast.mjs';
import { along, widgetPane } from './support/layout.mjs';

before(startApp);
after(stopApp);

const PILL = '.prompt-bar .pill.hid';
const SEED = [
	'setup coffee --kind moment',
	'setup sleep --kind on/off',
	'setup activity --kind change',
	'setup run --kind on/off',
	'setup body --kind change',
	'on sleep -y -t 01:00',
	'off sleep -y -t 07:00',
	'moment coffee -y -t 08:12',
	'change activity work -y -t 09:00',
	'moment coffee -y -t 10:40',
	'change activity lunch -y -t 12:30',
	'moment coffee -y -t 15:05',
	'on run 90m -y -t 15:30',
	'change body walk -y -t 16:00',
	'change body vertical,sit 3m -y -t 17:00',
	'change body vertical,sit -y -t 18:00',
	'change body lie 5m -y -t 19:00'
];
/** `#rrggbb` as a style says it back. */
const rgb = (hex) => `rgb(${[1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(', ')})`;
/** A page with no Collect, whose card reads the selected entries too. */
const NO_COLLECT = JSON.stringify(along('column', widgetPane('tail', 'tail'), widgetPane('note', 'welcome')));

for (const [screen, viewport] of Object.entries({ desktop: { width: 1280, height: 900 }, phone: { width: 375, height: 812 } })) {
	const shared = sharedApp({ viewport });
	const seeded = (fn, draft) =>
		shared.solo(async (app) => {
			for (const line of SEED) assert.equal((await app.runLine(line)).code, 0, line);
			// A quiet line lists no fields again, whose states' colors a multi-state is striped with.
			await app.redraw();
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
			const look = getComputedStyle(p);
			const lines = [...p.querySelectorAll('.said > span')];
			const label = getComputedStyle(p.querySelector('.label'));
			const over = (side) => {
				const at = [...p.querySelectorAll('.edge')].filter((e) => (side < 0 ? box(e).bottom <= box(picture).top : box(e).top >= box(picture).bottom));
				const middle = (el) => (box(el).left + box(el).right) / 2;
				if (at.some((e) => Math.abs(middle(e) - middle(picture)) > 0.5 || box(e).top < box(p).top + 4 || box(e).bottom > box(p).bottom - 4)) return 'astray';
				return at.map((e) => e.textContent).join();
			};
			return {
				stub: [...p.querySelectorAll('.label, .comma')].map((e) => e.textContent).join(''),
				refs: [...p.querySelectorAll('.label')].map((l) => getComputedStyle(l).color),
				ground: label.backgroundColor,
				width: box(p).width,
				height: box(p).height,
				inRow: box(p).top >= row.top && box(p).bottom <= row.bottom,
				/** Neither line is cut, and both are inside the pill. */
				fits: lines.every((l) => l.scrollWidth <= l.clientWidth && box(l).top >= box(p).top && box(l).bottom <= box(p).bottom),
				window: picture && box(picture).height,
				/** The time above the picture and the duration below it, on its center and clear of the rim. */
				above: picture && over(-1),
				under: picture && over(1),
				/** Each block's colors: none is the bare baseline, several a multi-state's stripes. */
				blocks: picture ? [...picture.children].map((i) => [...new Set(i.style.background.match(/rgb\([^)]*\)/g))]) : null,
				dot: !!picture?.querySelector('.dot'),
				/** What fills the pill, and the wide rim a change has inside its edge. */
				main: look.backgroundImage === 'none' ? [look.backgroundColor] : [...new Set(look.backgroundImage.match(/rgb\([^)]*\)/g))],
				rim: getComputedStyle(p, '::after').boxShadow.match(/rgba?\([^)]*\)/g)[1],
				fill: p.style.getPropertyValue('--pill'),
				words: lines[0].textContent,
				below: lines[1]?.textContent ?? ''
			};
		});
	}

	describe(screen, () => {
		test('one entry: its ref, a picture in the states’ own colors under its time and over its duration, and its field and state, for each kind', async (t) => {
			await seeded(async ({ page }, at, all) => {
				const colors = Object.fromEntries(
					Object.entries(all).map(([f, states]) => [f, Object.fromEntries(Object.entries(states).map(([s, c]) => [s, rgb(c)]))])
				);
				const { coffee, sleep, activity, run, body } = colors;
				const parallel = [body.vertical, body.sit];
				assert.equal(new Set([activity.work, activity.lunch, activity.field, body.walk, body.lie, body.field, ...parallel]).size, 8);
				// `was`: the pill's width at 375px before da_jjy4z2ma.
				const cases = [
					['coffee', '15:05', { was: 152, blocks: [[coffee.field]], dot: true, words: 'coffee' }],
					['sleep', '01:00', { was: 180, blocks: [[], [sleep.field]], words: 'sleep', below: 'on' }],
					['sleep', '07:00', { was: 189, blocks: [[sleep.field], []], words: 'sleep', below: 'off' }],
					['activity', '12:30', { was: 191, blocks: [[activity.work], [activity.lunch]], main: [activity.lunch], words: 'activity', below: 'lunch' }],
					['run', '15:30', { was: 183, blocks: [[], [run.field], []], words: 'run', below: 'on', under: '←90m' }],
					['body', '16:00', { was: 183, blocks: [[], [body.walk]], main: [body.walk], words: 'body', below: 'walk' }],
					['body', '17:00', { was: 252, blocks: [[body.walk], parallel, [body.walk]], words: 'body', below: 'vertical,sit', under: '←3m' }],
					['body', '18:00', { was: 250, blocks: [[body.walk], parallel], main: parallel, words: 'body', below: 'vertical,sit' }],
					['body', '19:00', { was: 174, blocks: [parallel, [body.lie], parallel], words: 'body', below: 'lie', under: '←5m' }]
				];
				const refs = JSON.parse((await page.evaluate(() => window.datum.runQuiet(['ids', '--ref', '--json']))).stdout);
				for (const [field, clock, { was, ...want }] of cases) {
					const hid = at(field, clock);
					const seen = await pillOf(page, [hid]);
					const stub = Object.keys(refs).find((r) => refs[r] === hid);
					const wanted = {
						dot: false,
						below: '',
						above: clock,
						under: '',
						main: [colors[field].field],
						rim: want.main ? colors[field].field : 'rgba(0, 0, 0, 0)',
						...want,
						stub,
						height: 48,
						window: want.under ? 20 : 30,
						inRow: true,
						fits: true,
						fill: all[field].field
					};
					assert.deepEqual(Object.fromEntries(Object.keys(wanted).map((k) => [k, seen[k]])), wanted, `${field} ${clock}`);
					t.diagnostic(`${field} ${clock}: ${Math.round(seen.width)}px wide, ${was} before`);
					assert.ok(seen.width < was, `${field} ${clock} is ${seen.width}px wide, ${was} before`);
					if (process.env.DATUM_SHOTS) await page.locator('.prompt-bar').screenshot({ path: `${process.env.DATUM_SHOTS}/${screen}-${field}-${clock.slice(0, 2)}.png` });
				}
			});
		});

		// The app has one theme, dark; what moves its grounds is the database's own color, whose lightest is shift 5 at sat 0.4 (`shiftMax`).
		test('a ref reads at 7:1 on its stub, and several in their fields’ colors at 4.5:1, on the default ground and the lightest', async (t) => {
			await seeded(async ({ page }, at) => {
				for (const [sat, shift] of [['1', '0%'], ['0.4', '5%']]) {
					await page.evaluate(([sat, shift]) => {
						document.documentElement.style.setProperty('--sat', sat);
						document.documentElement.style.setProperty('--shift', shift);
					}, [sat, shift]);
					const one = await pillOf(page, [at('coffee', '15:05')]);
					assert.ok(contrast(one.refs[0], one.ground) >= 7, `${one.refs[0]} on ${one.ground} is ${contrast(one.refs[0], one.ground)}:1`);
					const several = await pillOf(page, [at('coffee', '15:05'), at('body', '18:00'), at('run', '15:30'), at('sleep', '01:00')]);
					t.diagnostic(`sat ${sat} shift ${shift}: ${[one, several].map((p) => p.refs.map((r) => contrast(r, p.ground).toFixed(1))).join(' | ')}`);
					for (const ref of several.refs) assert.ok(contrast(ref, several.ground) >= 4.5, `${ref} on ${several.ground}`);
				}
			});
		});

		test('several entries: one pill, their refs in their own fields’ colors, no picture', async () => {
			await seeded(async ({ page }, at, colors) => {
				const three = await pillOf(page, [at('run', '15:30'), at('coffee', '15:05'), at('activity', '12:30')]);
				assert.equal(await page.locator(PILL).count(), 1);
				assert.deepEqual(
					[three.stub, three.blocks, three.words, three.below, three.fill, three.height],
					['_5, _6, _7', null, 'run, coffee, activity', '12:30 – 15:30', 'var(--ink)', 48]
				);
				assert.equal(new Set(three.refs).size, 3);

				const cups = await pillOf(page, [at('coffee', '08:12'), at('coffee', '10:40'), at('coffee', '15:05')]);
				assert.deepEqual([cups.blocks, cups.words, cups.below, cups.fill], [null, 'coffee ×3', '08:12, 10:40, 15:05', colors.coffee.field]);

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
		test('and so does selecting it with Collect up', () => leavesLast());
	});
}
