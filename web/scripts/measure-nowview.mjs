// Not a test: what the nowview's gestures cost a phone's frame (da_hxrff953). A day of entries, 390×640, touch, CPU 4×;
// a pan, a flick and its coast, a pinch and a double tap, each on a fresh window and the median of RUNS.
//
//   DATUM_TEST_LEVERS=1 pnpm run build && [CPU=4] [RUNS=5] [HISTORY=30m] [LABEL=before] [ONLY=pinch] node scripts/measure-nowview.mjs
//
// frames: how many were drawn. late: those over 20 ms after the one before (a 60 Hz frame is 16.7). longest: the longest, ms.
// layouts, styles: the browser's own counts, forced ones too.
// writes: the most the band's slide or scale was set in one frame. back: frames a coffee, read once each is painted, went
// over half a pixel against the way the gesture took it, or at all under a double tap. shifts: layout shifts the browser reported.

import { startApp, stopApp, withApp } from '../tests/support/app.mjs';
import { draft } from '../tests/support/layout.mjs';
import { PANE, TOUCH, soloNowview } from '../tests/support/nowview.mjs';
import { median } from './median.mjs';

const { CPU = 4, RUNS = 5, HISTORY = '30m', LABEL = '', ONLY = '' } = process.env;
const BAND = `${PANE} .nowview-band`;

/** A day of eight fields: a moment every few minutes, states on and off, one changing. */
const SEED = Array.from({ length: 30 }, (_, i) => [
	`occur coffee -t -${3 + 47 * i}`,
	`occur water -t -${8 + 47 * i}`,
	`occur mood ${i % 5} -t -${11 + 47 * i}`,
	`switch place ${['home', 'office', 'train'][i % 3]} -t -${14 + 47 * i}`,
	`${i % 2 ? 'start' : 'end'} reading -t -${17 + 47 * i}`,
	`switch project ${['a,b', 'c', 'a'][i % 3]} -t -${20 + 47 * i}`
])
	.reverse()
	.flat();

const watch = (page) =>
	page.evaluate((band) => {
		const seen = (window.__seen = { times: [], writes: 0, most: 0, xs: [], shifts: 0, on: true });
		const root = document.querySelector(band);
		seen.moved = new MutationObserver((all) => {
			seen.writes += all.filter((m) => m.target === root || m.target.classList.contains('slide')).length;
		});
		seen.moved.observe(root, { attributes: true, attributeFilter: ['style'], subtree: true });
		seen.shifted = new PerformanceObserver((l) => (seen.shifts += l.getEntries().length));
		seen.shifted.observe({ type: 'layout-shift' });
		// Read after the frame is painted, where the layout is clean and a read costs none.
		const marks = () => [...root.querySelectorAll('svg.svg [data-field="coffee"][data-at]')].map((m) => [m.dataset.at, m.getBoundingClientRect().left]);
		const r = root.getBoundingClientRect();
		const near = (all, x) => all.sort((a, b) => Math.abs(a[1] - x) - Math.abs(b[1] - x))[0];
		const mark = near(marks(), r.left + r.width * 0.3)[0];
		const painted = new MessageChannel();
		painted.port1.onmessage = () => {
			const at = near(marks().filter(([k]) => k === mark), seen.xs.at(-1) ?? r.left + r.width * 0.3);
			if (at) seen.xs.push(at[1]);
		};
		const frame = (t) => {
			painted.port2.postMessage(0);
			seen.times.push(t);
			seen.most = Math.max(seen.most, seen.writes);
			seen.writes = 0;
			if (seen.on) requestAnimationFrame(frame);
		};
		requestAnimationFrame(frame);
	}, BAND);

const counts = async (cdp) => Object.fromEntries((await cdp.send('Performance.getMetrics')).metrics.map((m) => [m.name, m.value]));

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

/** The gestures, each handed `send(type, points)` and the band's box; a move is 16 ms after the one before. */
const moves = async (send, n, at) => {
	for (let i = 1; i <= n; i++) {
		const then = Date.now();
		await send('touchMove', at(i / n));
		await wait(Math.max(0, 16 - (Date.now() - then)));
	}
};
const GESTURES = {
	pan: async (send, { x, y, w }) => {
		await send('touchStart', [[x + 40, y]]);
		await moves(send, 60, (k) => [[x + 40 + (w - 80) * k, y]]);
		await wait(150);
		await send('touchEnd', []);
	},
	flick: async (send, { x, y }) => {
		await send('touchStart', [[x + 40, y]]);
		await moves(send, 6, (k) => [[x + 40 + 160 * k, y]]);
		await send('touchEnd', []);
	},
	pinch: async (send, { x, y, w }) => {
		const two = (d) => [[x + w / 2 - d, y], [x + w / 2 + d, y]];
		await send('touchStart', two(120).slice(0, 1));
		await send('touchStart', two(120));
		await moves(send, 60, (k) => two(120 - 80 * k));
		await send('touchEnd', []);
	},
	'double tap': async (send, { x, y, w }) => {
		for (let i = 0; i < 2; i++) {
			await send('touchStart', [[x + w * 0.45, y]]);
			await wait(40);
			await send('touchEnd', []);
			await wait(100);
		}
	}
};

if (ONLY) for (const g of Object.keys(GESTURES)) if (g !== ONLY) delete GESTURES[g];
const rows = Object.fromEntries(Object.keys(GESTURES).map((g) => [g, []]));
await startApp();
try {
	await withApp(
		async (app) => {
			const { page } = app;
			for (const line of SEED) await app.runLine(line);
			await app.redraw();
			await app.idle();
			const cdp = await page.context().newCDPSession(page);
			await cdp.send('Performance.enable');
			for (let run = 0; run < +RUNS; run++)
				for (const [name, act] of Object.entries(GESTURES)) {
					await app.reload();
					await page.locator(`${BAND} svg.svg [data-field="coffee"][data-at]`).first().waitFor({ state: 'attached' });
					await app.idle();
					const r = await page.locator(BAND).boundingBox();
					const box = { x: r.x, y: r.y + r.height * 0.6, w: r.width };
					const send = (type, points) =>
						cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points.map(([x, y], id) => ({ id, x, y })) });
					await cdp.send('Emulation.setCPUThrottlingRate', { rate: +CPU });
					await wait(300);
					await watch(page);
					const was = await counts(cdp);
					await act(send, box);
					await wait(1500);
					const is = await counts(cdp);
					const seen = await page.evaluate(() => {
						const s = window.__seen;
						s.on = false;
						s.moved.disconnect();
						s.shifted.disconnect();
						return { xs: s.xs, times: s.times, most: s.most, shifts: s.shifts };
					});
					await cdp.send('Emulation.setCPUThrottlingRate', { rate: 1 });
					const gaps = seen.times.slice(1).map((t, i) => t - seen.times[i]);
					const way = name === 'double tap' ? 0 : Math.sign(seen.xs.at(-1) - seen.xs[0]);
					const steps = seen.xs.slice(1).map((x, i) => x - seen.xs[i]);
					rows[name].push({
						frames: gaps.length,
						late: gaps.filter((g) => g > 20).length,
						longest: Math.max(...gaps),
						layouts: is.LayoutCount - was.LayoutCount,
						styles: is.RecalcStyleCount - was.RecalcStyleCount,
						'script ms': (is.ScriptDuration - was.ScriptDuration) * 1000,
						'layout+style ms': (is.LayoutDuration + is.RecalcStyleDuration - was.LayoutDuration - was.RecalcStyleDuration) * 1000,
						writes: seen.most,
						back: steps.filter((d) => Math.abs(d) > 0.5 && Math.sign(d) !== way).length,
						shifts: seen.shifts
					});
				}
			if (app.errors.length) console.log('errors', app.errors);
		},
		{ ...TOUCH, prepare: (context) => context.addInitScript(draft, soloNowview({ history: HISTORY })) }
	);
} finally {
	await stopApp();
}
console.log(`${LABEL} history ${HISTORY}, CPU ${CPU}x, median of ${RUNS}`);
console.table(
	Object.fromEntries(
		Object.entries(rows).map(([g, all]) => [g, Object.fromEntries(Object.keys(all[0]).map((k) => [k, Math.round(median(all.map((r) => r[k])) * 10) / 10]))])
	)
);
