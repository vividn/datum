// The time dragged between now and a minute back, read in every frame (da_rls053ol). vividn, 2026-12-28: «the selected
// time briefly appears in the now section for -1m before shifting over to the left where it actually should be».
// Where a time belongs is read off the data on screen, a block of known ends, never off the picture's axis.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { DESKTOP, PHONE } from './support/layout.mjs';

before(startApp);
after(stopApp);

const MINUTE = 60_000;
// gym is still to come, so an instant past the now section has a block to be read off too.
const SEED = ['setup mood --verb switch --states good,bad,meh', 'setup run --verb start', 'setup gym --verb start', 'switch mood bad -t 14:00', 'start run -t 14:40', 'stop run -t 14:50', 'start gym -t 15:10', 'stop gym -t 15:20'];

/** `fn` on a picture on now drawn five minutes ago, and slid since: it flows with the clock. */
const aged = (device, fn) =>
	withApp(async (app) => {
		const { page, clock } = app;
		for (const line of SEED) assert.equal((await app.run(line.split(' '))).code, 0, line);
		await app.reload();
		await page.locator('section.pane[data-title="collect"] [data-field="mood"]').first().click();
		await page.locator('section.pane[data-title="nowview"] svg.svg .preview').first().waitFor({ state: 'attached' });
		await app.idle();
		await clock.forward(5 * MINUTE);
		await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
		await app.idle();
		await page.evaluate(() => {
			/** The nowview as drawn this frame, along time: its marks, and `xOf` an instant by the data on its side of now. */
			window.__drawn = () => {
				const svg = document.querySelector('section.pane[data-title="nowview"] svg.svg:not(.behind svg)');
				const down = !!svg?.closest('.nowview.vertical');
				const along = (r) => r && (down ? { from: r.top, long: r.height } : { from: r.left, long: r.width });
				const box = (s) => along(svg?.querySelector(s)?.getBoundingClientRect());
				const xOf = (t) => {
					const [run] = svg?.querySelectorAll('.block[data-field="run"]') ?? [];
					const b = along(run?.getBoundingClientRect());
					const [from, to] = [Date.parse(run?.dataset.from), Date.parse(run?.dataset.to)];
					if (t <= Date.now()) return b && b.from + ((t - from) * b.long) / (to - from);
					// One still to come is a box at its time, its length not drawn: the last is the one past the now section.
					const gym = [...(svg?.querySelectorAll('.block[data-field="gym"]') ?? [])].at(-1);
					const g = along(gym?.getBoundingClientRect());
					return b && g && g.from + ((t - Date.parse(gym.dataset.from)) * b.long) / (to - from);
				};
				return { box, xOf };
			};
		});
		await fn(app);
	}, { ...device, home: ON_COLLECT, clock: todayAt(15) });

const none = (all, wrong) => assert.deepEqual(all.filter(wrong).slice(0, 5), [], `of ${all.length} frames`);

for (const [name, device] of [['phone', PHONE], ['desktop', DESKTOP]]) {
	test(`${name}: dragged from now to −1m and back, the time and its preview stand where the clock says in every frame`, async () => {
		await aged(device, async ({ page }) => {
			await page.evaluate(() => {
				window.__frames = [];
				const read = () => {
					const { box, xOf } = window.__drawn();
					const [hint, line, section] = [box('.preview'), box('line.cursor'), box('.at-now rect.now-strip')];
					const c = window.datum.cursor.of();
					if (section) window.__frames.push({ at: c && xOf(Date.parse(c.at)), hint: hint?.from, line: line && line.from + line.long / 2, section: section.from });
					window.__reading = requestAnimationFrame(read);
				};
				read();
			});
			const frames = (n) => page.evaluate((n) => new Promise((done) => { const go = () => (n-- ? requestAnimationFrame(go) : done()); go(); }), n);
			const r = await page.locator('[data-time-bubble] .clock').boundingBox();
			const [x, y] = [r.x + r.width / 2, r.y + r.height / 2];
			await page.mouse.move(x, y);
			await page.mouse.down();
			// A step a frame, then each side held till the CLI has answered.
			for (const wait of [1, 1, 1, 30, 30, 30])
				for (const dx of [-3, -6, -9, -12, -9, -6, -3, 0]) {
					await page.mouse.move(x + dx, y);
					await frames(wait === 1 || dx === -12 || dx === 0 ? wait : 1);
				}
			await page.mouse.up();
			const seen = await page.evaluate(() => (cancelAnimationFrame(window.__reading), window.__frames));

			const [back, now] = [seen.filter((f) => f.at != null), seen.filter((f) => f.at == null)];
			assert.ok(back.length > 20 && now.length > 20, `${back.length} frames back, ${now.length} at now`);
			none(back, (f) => !(Math.abs(f.line - f.at) < 1.5));
			none(back, (f) => !(Math.abs(f.hint - f.at) < 1.5));
			none(now, (f) => f.line !== undefined || !(Math.abs(f.hint - f.section) < 1.5));
		});
	});

	for (const [what, sel] of Object.entries({
		'+10m from now': { rel: 0, span: 10, ahead: true },
		'+12m from five minutes ago': { back: 5, span: 12, ahead: true },
		'10m back from now': { rel: 0, span: 10 },
		'5m back from five minutes ago': { back: 5, span: 5 }
	}))
		test(`${name}: a length, ${what}, on a picture minutes old ends where the data puts its far end, in every frame`, async () => {
			await aged(device, async ({ page }) => {
				const seen = await page.evaluate(async ({ back, ...sel }) => {
					const at = Date.now() - (back ?? 0) * 60_000;
					window.datum.cursor.point(back ? { at: new Date(at), ...sel } : sel);
					const frames = [];
					for (let i = 0; i < 60; i++) {
						await new Promise(requestAnimationFrame);
						const { box, xOf } = window.__drawn();
						const band = box('.cursor-span');
						const want = xOf(at + (sel.ahead ? 1 : -1) * sel.span * 60_000);
						frames.push({ far: band && band.from + (sel.ahead ? band.long : 0), want });
					}
					return frames;
				}, sel);
				none(seen, (f) => !(Math.abs(f.far - f.want) < 1.5));
			});
		});
}
