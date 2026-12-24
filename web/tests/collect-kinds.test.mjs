// Collect's five kind buttons (da_21lg42cw), where its time section stood. vividn, 2026-12-24: «remove the time section
// in the collect widget … use that space to put 5 buttons, one for each of the kinds of fields, MOMENT, etc. they filter
// the list for that particular kind», «one at a time, but long pressing let's you select multiple like in other places»,
// in «just the standard accent color».

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp } from './support/app.mjs';
import { pickOption } from './support/layout.mjs';
import { pageWait } from './support/press.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const WIDGET = 'section.pane[data-title="collect"]';
const FIELDS = { MOMENT: 'coffee', 'ON/OFF': 'nap', CHANGE: 'room', RECORD: 'person', ALLDAY: 'weather' };
const KINDS = ['moment', 'on/off', 'change', 'record', 'allday'];
const ALL = Object.values(FIELDS).sort();
/** Past `HOLD_MS` (#lib/hold.ts). */
const HOLD = 600;

const SCREENS = {
	desktop: { viewport: { width: 1000, height: 800 } },
	phone: { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true } }
};

const shown = (page) => page.locator(`${WIDGET} .room [data-field]`).evaluateAll((all) => all.map((b) => b.dataset.field).sort());
const shows = (page, want) => until(() => shown(page), (seen) => String(seen) === String([...want].sort()));
const lit = (page) => page.locator(`${WIDGET} .kinds [aria-pressed="true"]`).allInnerTexts();
const button = (page, label) => page.locator(`${WIDGET} .kinds button`, { hasText: label });

const withFields = (shared, options, fn, skip = []) =>
	shared.fresh(async (app) => {
		const { page } = app;
		for (const [i, field] of Object.values(FIELDS).entries()) {
			if (skip.includes(field)) continue;
			const made = await app.run(['setup', field, '--kind', KINDS[i]]);
			assert.equal(made.code, 0, made.stderr);
		}
		await app.redraw();
		await shows(page, ALL.filter((f) => !skip.includes(f)));
		const tap = (label) => (options.device ? button(page, label).tap() : button(page, label).click());
		/** A real long press: the finger, or the mouse, down past the hold and up. */
		const hold = async (label) => {
			const r = await button(page, label).boundingBox();
			const [x, y] = [r.x + r.width / 2, r.y + r.height / 2];
			if (!options.device) {
				await page.mouse.move(x, y);
				await page.mouse.down();
				await pageWait(page, HOLD);
				return page.mouse.up();
			}
			const cdp = await page.context().newCDPSession(page);
			await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
			await pageWait(page, HOLD);
			await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
			await cdp.detach();
		};
		await fn({ app, page, tap, hold });
		assert.deepEqual(app.errors, []);
	});

for (const [screen, options] of Object.entries(SCREENS))
	describe(`collect's kind buttons, ${screen}`, () => {
		const shared = sharedApp(options);
		test('a tap shows its kind alone, one at a time, the lit one’s tap shows all, and the time section is gone', () =>
			withFields(shared, options, async ({ page, tap }) => {
				assert.deepEqual(await page.locator(`${WIDGET} .kinds button`).allInnerTexts(), Object.keys(FIELDS));
				assert.equal(await page.locator(`${WIDGET} :is([data-when], [data-when-clock], [data-part])`).count(), 0);
				for (const [label, field] of Object.entries(FIELDS)) {
					await tap(label);
					await shows(page, [field]);
					assert.deepEqual(await lit(page), [label]);
				}
				await tap('ALLDAY');
				await shows(page, ALL);
				assert.deepEqual(await lit(page), []);
			}));

		test('a long press adds a kind, both shown, and takes one out; a tap is back to one', () =>
			withFields(shared, options, async ({ page, tap, hold }) => {
				await tap('MOMENT');
				await hold('CHANGE');
				await shows(page, ['coffee', 'room']);
				assert.deepEqual(await lit(page), ['MOMENT', 'CHANGE']);
				await hold('MOMENT');
				await shows(page, ['room']);
				await hold('RECORD');
				await tap('ON/OFF');
				await shows(page, ['nap']);
				assert.deepEqual(await lit(page), ['ON/OFF']);
			}));

		test('a kind with no fields says so, and its button still clears it', () =>
			withFields(
				shared,
				options,
				async ({ page, tap }) => {
					await tap('RECORD');
					await shows(page, []);
					assert.match(await page.locator(`${WIDGET} .room .hint`).innerText(), /RECORD/);
					await page.locator(`${WIDGET} [data-strip]`).waitFor();
					await tap('RECORD');
					await shows(page, ALL.filter((f) => f !== 'person'));
				},
				['person']
			));

		if (options.device)
			test('in a pane one row tall they take two columns, scrolled, and leave the rows half its width', () =>
				withFields(shared, options, async ({ page, tap }) => {
					await page.setViewportSize({ width: 390, height: 640 });
					try {
						const boxes = () => page.locator(WIDGET).evaluate((w) => ['.kinds', '.fields'].map((s) => w.querySelector(s).getBoundingClientRect()).map((r) => [r.width, r.height]));
						await until(boxes, ([kinds, fields]) => fields[1] < 52 && kinds[0] < fields[0] / 2);
						await tap('ALLDAY');
						await shows(page, ['weather']);
					} finally {
						await page.setViewportSize(options.viewport);
					}
				}));

		for (const side of ['left', 'right'])
			test(`side: ${side}: they stand between the strip and the rows, apart, on screen, a finger's 24px each, in the accent; an open field has their room`, () =>
				withFields(shared, options, async ({ page, tap }) => {
					if (side === 'right') await pickOption(page, await page.locator(WIDGET).getAttribute('data-pane'), 'side', 'right');
					await tap('MOMENT');
					const look = () =>
						page.locator(WIDGET).evaluate((w) => {
							const r = (e) => (({ left, right, top, bottom }) => ({ left, right, top, bottom }))(e.getBoundingClientRect());
							const probe = w.appendChild(document.createElement('i'));
							probe.style.color = 'var(--accent)';
							const accent = getComputedStyle(probe).color;
							probe.remove();
							return {
								accent,
								widget: r(w),
								strip: r(w.querySelector('[data-strip]')),
								field: r(w.querySelector('.room [data-field]')),
								kinds: [...w.querySelectorAll('.kinds button')].map((b) => ({ ...r(b), border: getComputedStyle(b).borderTopColor, ground: getComputedStyle(b).backgroundColor }))
							};
						});
					const { accent, widget, strip, field, kinds } = await until(look, ({ field, kinds }) => kinds.every((k) => (side === 'left' ? k.right < field.left : k.left > field.right)));
					const said = JSON.stringify({ widget, strip, field, kinds });
					for (const [i, k] of kinds.entries()) {
						assert.ok(k.bottom - k.top >= 23.9 && k.top >= widget.top && k.bottom <= widget.bottom, `${i} is short or cut: ${said}`);
						assert.ok(side === 'left' ? k.left > strip.right && k.right < field.left : k.right < strip.left && k.left > field.right, `${i} is not between: ${said}`);
						assert.equal(k.border, accent);
						assert.equal(k.ground === accent, i === 0, `only the lit one is filled: ${said}`);
						for (const o of kinds.slice(i + 1)) assert.ok(k.right <= o.left || o.right <= k.left || k.bottom <= o.top || o.bottom <= k.top, `two meet: ${said}`);
					}
					if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/kinds-${screen}-${side}.png` });
					await tap('MOMENT');
					await shows(page, ALL);
					await page.locator(`${WIDGET} .room [data-field="room"]`).dispatchEvent('click');
					await page.locator(`${WIDGET} [data-open-field="room"]`).waitFor();
					assert.equal(await page.locator(`${WIDGET} .kinds`).count(), 0);
				}));
	});
