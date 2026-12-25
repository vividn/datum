// No hover look stays on a touch screen (da_h71t52ut), vividn, 2026-12-22, of the iPhone's tab bar: «if you touch a
// tab, and then move your thumb of it before releasing it stays highlighted in an odd way», and «happens on android
// too». A phone keeps `:hover` on what was last touched, so vite.config.ts's `datum-hover-guard` puts every `:hover` rule in `@media (hover: hover)`.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { PHONE } from './support/layout.mjs';

before(startApp);
after(stopApp);

/** What a press could leave on the tab: its look, its attributes (classes and drag marks too), focus and `:active`. */
const left = (tab) =>
	tab.evaluate((el) => {
		const { color, backgroundColor, borderColor, boxShadow, outlineStyle, opacity, transform } = getComputedStyle(el);
		return {
			look: { color, backgroundColor, borderColor, boxShadow, outlineStyle, opacity, transform },
			attributes: Object.fromEntries([...el.attributes].map((a) => [a.name, a.value]).filter(([, v]) => v)),
			focus: el.matches(':focus'),
			active: el.matches(':active')
		};
	});

test('a tab touched and slid off, at once or after a hold, looks as it did untouched', () =>
	withApp(
		async ({ page }) => {
			await page.locator('nav.root-bar[aria-busy="false"]').waitFor();
			const tab = page.locator('nav.root-bar .tab:not([aria-selected="true"]):not(.plus)').first();
			const untouched = await left(tab);
			const box = await tab.boundingBox();
			const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
			const cdp = await page.context().newCDPSession(page);
			const touch = (type, ...touchPoints) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints });
			await page.evaluate(() => {
				window.__ends = [];
				for (const t of ['pointerup', 'pointercancel']) addEventListener(t, () => window.__ends.push(t), true);
			});
			const slideOff = async (held, lift) => {
				await touch('touchStart', { x, y });
				if (held) await tab.and(page.locator('[data-dragging]')).waitFor();
				for (let i = 1; i <= 5; i++) await touch('touchMove', { x, y: y - i * 40 });
				await touch(lift);
				// On a loaded box the page hears a cancel some ms after CDP has answered (da_2obkikw4).
				await page.waitForFunction(() => window.__ends.length);
				return page.evaluate(() => window.__ends.splice(0));
			};
			for (const [held, lift] of [[false, 'touchEnd'], [true, 'touchEnd'], [false, 'touchCancel'], [true, 'touchCancel']]) {
				const ends = await slideOff(held, lift);
				assert.equal(ends.length, 1, `${held} ${lift}: ${ends}`);
				if (lift === 'touchCancel') assert.deepEqual(ends, ['pointercancel']);
				// A held tab lifts, and settles back over a quarter second (da_zakusoko).
				await page.locator('nav.root-bar [data-lifted]').waitFor({ state: 'detached' });
				assert.deepEqual(await left(tab), untouched, `held ${held}, ${lift}`);
			}

			// Chromium's emulated touch drops `:hover` as the finger slides off, where a phone keeps it: kept here by hand,
			// with the focus and the press a phone could keep.
			await tab.evaluate((el) => el.setAttribute('data-touched', ''));
			await cdp.send('DOM.enable');
			await cdp.send('CSS.enable');
			const { root } = await cdp.send('DOM.getDocument');
			const { nodeId } = await cdp.send('DOM.querySelector', { nodeId: root.nodeId, selector: '[data-touched]' });
			for (const state of ['hover', 'focus', 'active']) {
				await cdp.send('CSS.forcePseudoState', { nodeId, forcedPseudoClasses: [state] });
				assert.deepEqual((await left(tab)).look, untouched.look, `:${state} kept`);
			}
		},
		{ ...PHONE, home: ON_COLLECT }
	));

test('every :hover rule the app ships is under @media (hover: hover), the scrollbar rule aside', () =>
	withApp(async ({ page }) => {
		const dir = new URL('../build/_app/immutable/assets/', import.meta.url);
		const sheets = readdirSync(dir).filter((f) => f.endsWith('.css')).map((f) => readFileSync(new URL(f, dir), 'utf8'));
		const { guarded, bare } = await page.evaluate((sheets) => {
			const found = { guarded: [], bare: [] };
			const walk = (rules, ok) => {
				for (const r of rules) {
					if (r.selectorText?.includes(':hover')) found[ok ? 'guarded' : 'bare'].push(r.selectorText);
					if (r.cssRules) walk(r.cssRules, ok || r.media?.mediaText === '(hover: hover)');
				}
			};
			for (const css of sheets) {
				const sheet = new CSSStyleSheet();
				sheet.replaceSync(css);
				walk(sheet.cssRules, false);
			}
			return found;
		}, sheets);
		assert.deepEqual(bare, [':hover'], "app.css's `*:hover`, which keeps a touch where it lands (vite.config.ts), and no other");
		assert.ok(guarded.length, 'the build has :hover rules');
	}));
