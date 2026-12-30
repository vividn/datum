// The chosen field is the bar's first section, its state the second, and its
// keys boxes after them (da_ljl0j4av).
//
// vividn, 2026-12-24: «when they are selected they slide in on the input bar
// from the left, take up the whole height and have a triangle end to them»,
// «a chosen state should be a second segment», «if it has required or optional
// keys they also appear as boxes afterwards», and «when an entry pill is
// selected … it should go down to the output line beneath it».

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { seedLines, sharedApp, startApp, stopApp } from './support/app.mjs';
import { contrast } from './support/contrast.mjs';
import { DESKTOP, ONE_PANE, PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const BAR = '.prompt-bar';
const FIELD = `${BAR} .segments .pill.field`;
const STATE = `${BAR} .segments .pill.state`;
const LONG = 'a_field_with_a_name_of_forty_characters_';
const SEED = [
	"setup coffee --kind moment --color '#ffa500'",
	"setup mood --kind change --states happy,sad --color '#0000ff' --state-color happy=#00aa00 --state-color sad=#aa00aa",
	'setup tea --kind moment --data-key amount --data-key cups=1'
];
const field = (text, more) => ({ id: 'field', kind: 'field', text, ...more });
const state = (text) => ({ id: 'state', kind: 'state', text });

/** The pills set, and what slides at rest. */
async function load(page, ...pills) {
	await page.evaluate((all) => window.datum.bar.setPills(all), pills);
	await still(page);
}
const still = (page) =>
	page.evaluate(async () => {
		const frame = () => new Promise(requestAnimationFrame);
		const moving = () => document.getAnimations().some((a) => a.effect?.target?.closest?.('.segments, .filter'));
		do await frame(), await frame();
		while (moving());
	});
const rect = (page, selector) =>
	page.locator(selector).evaluate((el) => {
		const { left, right, top, bottom, width, height } = el.getBoundingClientRect();
		return { left, right, top, bottom, width, height };
	});
const near = (a, b, what, by = 1) => assert.ok(Math.abs(a - b) <= by, `${what}: ${a}, not ${b}`);
/** The radii, clockwise from the top left. */
const corners = (page, selector) =>
	page.locator(selector).evaluate((el) => {
		const css = getComputedStyle(el);
		return [css.borderTopLeftRadius, css.borderTopRightRadius, css.borderBottomRightRadius, css.borderBottomLeftRadius];
	});
/** The state's end: two rounded corners, a quarter of its height each, and a straight edge between them. */
async function roundedRectangle(page) {
	const [topLeft, topRight, bottomRight, bottomLeft] = await corners(page, STATE);
	assert.deepEqual([topLeft, bottomLeft], ['0px', '0px'], 'the state’s left is not square');
	assert.equal(topRight, bottomRight);
	near(parseFloat(topRight), (await rect(page, STATE)).height / 4, 'the state’s corner');
}

for (const [screen, { viewport, device }] of [
	['desktop', DESKTOP],
	['phone', PHONE]
]) {
	const shared = sharedApp({ viewport, device });
	/** The app on one CLI widget, the fields seeded. */
	const onBar = (fn) =>
		shared.solo(async (app) => {
			await seedLines(app, SEED);
			await fn(app, app.page);
			assert.deepEqual(app.errors, []);
		}, ONE_PANE);

	describe(`on a ${screen}`, () => {
		test('the field is the bar’s height at its left edge, its point past its name; its state is 90% and starts under the point', async () => {
			await onBar(async (app, page) => {
				await load(page, field('mood'), state('happy'));
				const [bar, seg, point, name, said, input] = await Promise.all(
					[`${BAR} .section.input`, FIELD, `${FIELD} .tip`, `${FIELD} .label`, STATE, `${BAR} input`].map((s) => rect(page, s))
				);
				near(seg.left, bar.left, 'the left edge');
				near(seg.height, bar.height, 'the height');
				near(point.right, seg.right, 'the point’s end');
				assert.ok(point.left >= name.right - 1 && point.width > 10, 'the point is not past the name');
				near(said.height, 0.9 * bar.height, 'the state’s height');
				near(said.top - bar.top, bar.bottom - said.bottom, 'the state is not centered');
				near(said.left, point.left, 'the state’s start');
				assert.ok(input.left >= said.right, 'the text starts under the state');
				assert.equal(await page.locator(STATE).evaluate((el) => getComputedStyle(el).backgroundColor), 'rgb(0, 170, 0)');
				await roundedRectangle(page);
				assert.deepEqual(await corners(page, FIELD), ['0px', '0px', '0px', '0px'], 'a rounded pill');

				await page.locator(`${FIELD} button`).click();
				await until(() => page.locator(`${BAR} .segments .pill`).count(), (n) => n === 0);
				assert.deepEqual(await page.evaluate(() => window.datum.bar.pills()), []);
			});
		});

		// da_iqee9uu7. The app has one theme, dark; its lightest ground is a database's own color at sat 0.4, shift 5 (`shiftMax`).
		test('its name and lock read at 4.5:1 on a dark field, a light one and a middling one, and as context, on the default ground and the lightest', async (t) => {
			await onBar(async (app, page) => {
				const colors = { wine: '#5a1010', lemon: '#fff3a0', ash: '#808080' };
				await seedLines(app, Object.entries(colors).map(([name, color]) => `setup ${name} --kind moment --color '${color}'`));
				const color = (selector, property = 'color') => page.locator(selector).evaluate((el, p) => getComputedStyle(el)[p], property);
				/** The ground behind it: the nearest ancestor's that is painted. */
				const under = (selector) =>
					page.locator(selector).evaluate((el) => {
						const ground = () => getComputedStyle(el).backgroundColor;
						while (ground() === 'rgba(0, 0, 0, 0)') el = el.parentElement;
						return ground();
					});
				const reads = (ink, on, what) => {
					t.diagnostic(`${what}: ${ink} on ${on} is ${contrast(ink, on).toFixed(1)}:1`);
					assert.ok(contrast(ink, on) >= 4.5, `${what}: ${ink} on ${on} is ${contrast(ink, on)}:1`);
				};
				for (const [sat, shift] of [['1', '0%'], ['0.4', '5%']]) {
					await page.evaluate(([sat, shift]) => {
						document.documentElement.style.setProperty('--sat', sat);
						document.documentElement.style.setProperty('--shift', shift);
					}, [sat, shift]);
					for (const name of Object.keys(colors)) {
						await load(page);
						await load(page, field(name, { locked: true }));
						const fill = await color(`${FIELD} .tip`, 'fill');
						reads(await color(`${FIELD} .label`), fill, `${name}'s name at shift ${shift}`);
						reads(await color(`${FIELD} .lock`), fill, `${name}'s lock at shift ${shift}`);

						// Beside an entry it is context, an outline with no fill.
						await load(page, field(name), { id: 'hid', kind: 'hid', text: 'abcdefgh' });
						const context = `${screen === 'phone' ? '.last-strip' : BAR} .pill.context`;
						reads(await color(`${context} .label`), await under(context), `${name} as context at shift ${shift}`);
					}
				}
			});
		});

		test('several states are one segment, each in its color, cut at the comma', async () => {
			await onBar(async (app, page) => {
				await load(page, field('mood'), state('happy,sad'));
				assert.equal(await page.locator(STATE).count(), 1);
				assert.deepEqual(
					await page.locator(STATE).evaluate((el) => [
						el.textContent,
						getComputedStyle(el.querySelector('.label')).backgroundColor,
						getComputedStyle(el.querySelector('.comma'), '::before').backgroundColor
					]),
					['happy,sad', 'rgb(0, 170, 0)', 'rgb(170, 0, 170)']
				);
				await roundedRectangle(page);
			});
		});

		test('a long name is smaller, then cut, within 40% of the bar', async () => {
			await onBar(async (app, page) => {
				const size = () => page.locator(FIELD).evaluate((el) => parseFloat(getComputedStyle(el).fontSize));
				await load(page, field('coffee'));
				const full = await size();
				await load(page, field(LONG));
				const [bar, seg] = [await rect(page, `${BAR} .section.input`), await rect(page, FIELD)];
				assert.ok((await size()) < full && (await size()) >= 0.75 * full - 0.1, `${await size()} of ${full}`);
				assert.ok(seg.width <= 0.4 * bar.width + 1, `${seg.width} of ${bar.width}`);
				if (screen === 'phone') assert.ok(await page.locator(`${FIELD} .label`).evaluate((el) => el.scrollWidth > el.clientWidth), 'not cut');
			});
		});

		test('the keys are boxes named on their border; typing fills the caret’s, a space goes on, and the line runs', async () => {
			await onBar(async (app, page) => {
				await load(page, field('tea'));
				const input = page.locator(`${BAR} input`);
				const boxes = () =>
					page.locator(`${BAR} .run`).evaluate((run) =>
						[...run.querySelectorAll('.box')].map((el) => [
							el.dataset.key ?? el.getAttribute('aria-label'),
							getComputedStyle(el).borderTopStyle,
							Math.round(el.getBoundingClientRect().height)
						])
					);
				assert.deepEqual(await boxes(), [['amount', 'solid', 42], ['cups', 'dotted', 42]]);
				assert.equal(await page.locator(`${BAR} .box[data-key="cups"] .default`).textContent(), '1');
				const [tag, box] = [await rect(page, `${BAR} .box[data-key="cups"] .name`), await rect(page, `${BAR} .box[data-key="cups"]`)];
				assert.ok(tag.top < box.top && tag.bottom > box.top, 'the name is not on the border');

				await input.click();
				await page.keyboard.type('3 2');
				const bare = async () => (await input.inputValue()).replaceAll('\u200b', '');
				assert.equal(await bare(), '2');
				assert.equal(await input.getAttribute('aria-label'), 'cups');
				await page.keyboard.press('ArrowLeft');
				await page.keyboard.press('ArrowLeft');
				await until(bare, (v) => v === '3');
				await page.keyboard.type('4');
				await page.keyboard.press('ArrowRight');
				await until(bare, (v) => v === '2');
				await page.keyboard.press('End');
				await page.keyboard.press('Backspace');
				await page.keyboard.press('Backspace');
				await until(bare, (v) => v === '34');
				await page.keyboard.type('5 6');
				await page.keyboard.press('Enter');
				const [entry] = await until(app.entries, (es) => es.some((e) => e.field === 'tea'));
				assert.equal((await page.evaluate(() => window.datum.bar.last())).line, 'tea 345 6');
				assert.deepEqual(entry.data, { amount: 345, cups: 6 });
			});
		});

		test('words typed before the field stand before it, and the line runs as shown', async () => {
			await onBar(async (app, page) => {
				await page.locator(`${BAR} input`).fill('tail');
				await load(page, field('coffee'));
				assert.equal(await page.locator(FIELD).count(), 0);
				const [bar, seg, input] = await Promise.all([`${BAR} .section.input`, `${BAR} .run .pill.field`, `${BAR} input`].map((s) => rect(page, s)));
				near(seg.height, bar.height, 'the height');
				assert.ok(seg.left >= input.right - 6, 'the field is not after the word');
				await page.locator(`${BAR} input`).press('Enter');
				await until(() => page.evaluate(() => window.datum.bar.last()?.line), (l) => l === 'tail coffee');
			});
		});

		test('an entry selected puts the field in the strip as a filter, and back as it goes', async () => {
			await onBar(async (app, page) => {
				const hid = { id: 'hid', kind: 'hid', text: 'abcdefgh' };
				await load(page, field('coffee'), hid);
				assert.equal(await page.locator(FIELD).count(), 0);
				const strip = page.locator('.last-strip .pill.field.context');
				if (screen === 'phone') {
					assert.equal(await page.locator(`${BAR} .pill.field`).count(), 0);
					assert.equal(await page.locator('.last-strip .last').count(), 0, 'the last output beside the filter');
					near((await rect(page, '.last-strip .filter')).left, 0, 'the strip’s left');
				} else assert.ok(await page.locator(`${BAR} .line .pill.field.context`).isVisible());
				await load(page, field('coffee'));
				assert.equal(await strip.count(), 0);
				near((await rect(page, FIELD)).left, (await rect(page, `${BAR} .section.input`)).left, 'the left edge');
			});
		});

		test('it slides in and out, the state after it, and not under reduced motion', async () => {
			await onBar(async (app, page) => {
				/** Every x the pill's left edge had, a frame at a time, until it rests. */
				const path = (pills, selector) =>
					page.evaluate(
						async ([pills, selector]) => {
							const xs = [];
							window.datum.bar.setPills(pills);
							for (let i = 0; i < 400; i++) {
								await new Promise(requestAnimationFrame);
								const el = document.querySelector(selector);
								if (el) xs.push(el.getBoundingClientRect().left);
								if (i > 3 && !document.getAnimations().some((a) => a.effect?.target?.closest?.('.segments'))) break;
							}
							return xs;
						},
						[pills, selector]
					);
				const edge = (await rect(page, `${BAR} .section.input`)).left;
				const inward = await path([field('mood'), state('happy')], FIELD);
				assert.ok(inward[0] < edge - 5, `it began at ${inward[0]}`);
				near(inward.at(-1), edge, 'it rests');
				assert.ok((await path([], FIELD)).some((x) => x < edge - 5), 'it did not slide out');
				await page.emulateMedia({ reducedMotion: 'reduce' });
				for (const x of await path([field('mood')], FIELD)) near(x, edge, 'moved under reduced motion');
				await page.emulateMedia({ reducedMotion: null });
			});
		});
	});
}
