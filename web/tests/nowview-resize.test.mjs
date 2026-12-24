// The nowview's axis labels keep their size while the picture is stretched
// (da-0zd8t). vividn, 2026-12-02, on an iPhone SE: «when resizing nowview,
// the axis labels stretch instead of staying the same size», and of a pinch:
// «the zoom seemed normal (other than axis labels also stretching)». A
// border's drag stretches the picture along time alone until the picture
// drawn for the new box lands, as a pinch does, and every label is scaled
// back: only the axis's span changes. At a phone's size and a desktop's, in
// chromium and, where it launches, webkit (CI launches chromium only).

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { chromium, devices, webkit } from 'playwright';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { along, draft, enterLayoutMode, widgetPane } from './support/layout.mjs';

before(startApp);
after(stopApp);

const PANE = 'section.pane[data-title="nowview"]';
const BAND = `${PANE} .nowview-band`;

/** Two nowview panes' worth of layout: the nowview beside the tail, so a drag of the border between them changes its width. */
const beside = (() => {
	const tree = along('row', widgetPane('nv', 'nowview', { history: '30m' }), widgetPane('t', 'tail'));
	tree.root.tabs[0].content.ratios = [0.7, 0.3];
	return JSON.stringify(tree);
})();

/** Each tick label on screen inside the band, by its words: its height and its width per character, as drawn. */
const labels = (page) =>
	page.evaluate((band) => {
		const box = document.querySelector(band).getBoundingClientRect();
		return Object.fromEntries(
			[...document.querySelectorAll(`${band} svg.svg .tick-label`)].flatMap((l) => {
				const r = l.getBoundingClientRect();
				const seen = getComputedStyle(l).visibility !== 'hidden' && r.width > 0 && r.left >= box.left && r.right <= box.right;
				return seen ? [[l.textContent, { height: r.height, perChar: r.width / l.textContent.length, x: r.left + r.width / 2 }]] : [];
			})
		);
	}, BAND);

/** Where `now` differs from `then` by more than a pixel, a label's height or its width per character. */
const resized = (then, now, when) =>
	Object.entries(now).flatMap(([words, l]) =>
		['height', 'perChar'].flatMap((k) => (Math.abs(l[k] - then[k]) > 1 ? [`${when}: «${words}»'s ${k} is ${l[k].toFixed(2)}, was ${then[k].toFixed(2)}`] : []))
	);

/** The labels' size at rest: they are all one font, so any one of them. */
const atRest = (shown) => {
	const all = Object.values(shown);
	assert.ok(all.length >= 2, `no two tick labels in the band: ${JSON.stringify(shown)}`);
	return all[0];
};

const zoomOf = (page) => page.locator(BAND).evaluate((b) => Number(b.style.getPropertyValue('--zoom')));

/**
 * Wait until `--zoom` is the band's box, as it is laid out now, over its picture. `--zoom` alone lags the box by a
 * frame: a picture drawn for a drag's middle reads 1 until then, and the last one is not yet asked for, so `idle` holds
 * too (da_rpal631v).
 */
const caughtUp = (page, stretched) =>
	page.waitForFunction(
		([band, stretched]) => {
			const b = document.querySelector(band);
			const body = b.querySelector('.body');
			const css = getComputedStyle(body);
			const box = body.getBoundingClientRect().width - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight);
			const zoom = Number(b.style.getPropertyValue('--zoom'));
			// The app floors the box: up to a pixel off, where a drag's step is tens.
			return Math.abs(box - zoom * b.querySelector('svg.svg').getAttribute('width')) < 1.5 && (stretched ? Math.abs(zoom - 1) > 0.1 : zoom === 1);
		},
		[BAND, stretched]
	);

/** Wait for the picture of the band's own size: nothing stretched. */
async function unstretched(page, when) {
	try {
		await caughtUp(page, false);
	} catch {
		const seen = await page.evaluate((band) => {
			const b = document.querySelector(band);
			const body = b.querySelector('.body');
			const svg = b.querySelector('svg.svg');
			return { zoom: b.style.getPropertyValue('--zoom'), body: body?.getBoundingClientRect().width, css: body && getComputedStyle(body).width, svg: svg?.getAttribute('width') };
		}, BAND);
		assert.fail(`${when}: still stretched ${JSON.stringify(seen)}`);
	}
}

/**
 * Hold every nowview the page asks for until `release`, so no picture drawn
 * for the new box lands under the drag, however loaded the box: what is
 * measured there is the stretch.
 */
const hold = (page) =>
	page.evaluate(() => {
		window.__datumHeld = new Promise((open) => (window.__datumRelease = open));
		if (window.__datumHolding) return;
		window.__datumHolding = true;
		const previous = window.datum.setRunner(async (argv, ...rest) => {
			if (argv[0] === 'nowview') await window.__datumHeld;
			return previous(argv, ...rest);
		});
	});
const release = (page) => page.evaluate(() => window.__datumRelease());

async function ready(app) {
	await app.runLine('occur coffee -y -t 10:00');
	await app.page.locator(`${BAND} svg.svg .tick-label`).first().waitFor({ state: 'attached' });
	await app.idle();
}

/** Two fingers over the band's middle, `from` px apart, drawn to `to`: pointer events, which is what the widget reads, in any engine. */
async function pinch(page, from, to, midway) {
	const box = await page.locator(BAND).boundingBox();
	const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
	const fire = (type, apart, ids) =>
		page.evaluate(
			({ type, x, y, apart, ids, band }) => {
				for (const id of ids) {
					const at = { clientX: x + (id === 1 ? -apart : apart) / 2, clientY: y };
					const target = type === 'pointerdown' ? document.querySelector(band) : window;
					target.dispatchEvent(new PointerEvent(type, { ...at, pointerId: id, pointerType: 'touch', isPrimary: id === 1, bubbles: true, cancelable: true }));
				}
			},
			{ type, x, y, apart, ids, band: BAND }
		);
	await fire('pointerdown', from, [1]);
	await fire('pointerdown', from, [2]);
	for (let i = 1; i <= 6; i++) await fire('pointermove', from + ((to - from) * i) / 6, [1, 2]);
	// The band is scaled on the frame after the moves (da_hxrff953).
	await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
	await midway();
	await fire('pointerup', to, [1, 2]);
}

async function launchable(engine) {
	try {
		await (await engine.launch()).close();
		return true;
	} catch {
		return false;
	}
}
const available = new Map(await Promise.all([chromium, webkit].map(async (engine) => [engine, await launchable(engine)])));

const sizes = [
	['a phone', { device: devices['iPhone SE (3rd gen)'] }],
	['a desktop', { viewport: { width: 1280, height: 900 } }]
];

for (const engine of [chromium, webkit]) {
	const skip = !available.get(engine) && `${engine.name()} cannot be launched here`;
	describe(`${engine.name()}: the nowview's labels keep their size`, { skip }, () => {
		for (const [name, size] of sizes)
			test(`on ${name}, through a border's drag and after its drop, while the axis stretches`, async () => {
				await withApp(
					async (app) => {
						const { page } = app;
						await ready(app);
						const rest = atRest(await labels(page));
						await enterLayoutMode(page);
						const by = (await page.locator(BAND).boundingBox()).width * 0.4;
						for (const [way, sign] of [
							['wider', 1],
							['narrower', -1]
						]) {
							const before = await labels(page);
							const border = await page.locator('.border[role="separator"]').first().boundingBox();
							const [x, y] = [border.x + border.width / 2, border.y + border.height / 2];
							const to = x + sign * by;
							await hold(page);
							await page.mouse.move(x, y);
							await page.mouse.down();
							for (let i = 1; i <= 6; i++) await page.mouse.move(x + ((to - x) * i) / 6, y);
							// The stretch comes at the box's next resize observation, a frame behind the move; the control below names it if it never does.
							await caughtUp(page, true).catch(() => {});
							const during = await labels(page);
							assert.deepEqual(resized(rest, during, `${way}, under the drag`), []);
							// The control: the picture is stretched along time under the drag, not yet redrawn.
							const zoom = await zoomOf(page);
							assert.ok(Math.abs(zoom - 1) > 0.1, `${way}: the drag stretched nothing (--zoom ${zoom})`);
							// Only the axis's span: two labels apart as far as the stretch says.
							const [a, b] = Object.keys(before).filter((w) => w in during);
							if (a && b) {
								const ratio = (during[b].x - during[a].x) / (before[b].x - before[a].x);
								assert.ok(Math.abs(ratio - zoom) < 0.05, `${way}: «${a}» to «${b}» spread by ${ratio}, the stretch is ${zoom}`);
							}
							await release(page);
							await page.mouse.up();
							await unstretched(page, `${way}, after the drop`);
							await app.idle();
							assert.deepEqual(resized(rest, await labels(page), `${way}, after the drop`), []);
						}
						assert.deepEqual(app.errors, []);
					},
					{ engine: engine === webkit ? webkit : undefined, ...size, prepare: (context) => context.addInitScript(draft, beside) }
				);
			});

		test('on a phone, under a pinch apart and together', async () => {
			await withApp(
				async (app) => {
					const { page } = app;
					await ready(app);
					const rest = atRest(await labels(page));
					for (const [way, from, to] of [
						['apart', 100, 250],
						['together', 250, 100]
					]) {
						await pinch(page, from, to, async () => {
							const zoom = await zoomOf(page);
							assert.ok(Math.abs(zoom - 1) > 0.1, `${way}: the pinch stretched nothing (--zoom ${zoom})`);
							assert.deepEqual(resized(rest, await labels(page), `${way}, under the fingers`), []);
						});
						await unstretched(page, `${way}, after the release`);
						await app.idle();
						assert.deepEqual(resized(rest, await labels(page), `${way}, after the release`), []);
					}
					assert.deepEqual(app.errors, []);
				},
				{ engine: engine === webkit ? webkit : undefined, device: devices['iPhone SE (3rd gen)'], prepare: (context) => context.addInitScript(draft, beside) }
			);
		});
	});
}

/** The handles' words, as a reader's screen reader says them: they name the tick each stands on. */
const handles = (page) => page.locator(`${PANE} .nowview-handles button`).evaluateAll((bs) => bs.map((b) => b.getAttribute('aria-label')));

// A maximize let go of puts the box back, and the stretch with it: the
// handles read under the stretch stood on a tick it had moved, and kept it
// at rest (da-gnf3n: «-10m» read «-20m» after the pane came back).
test("after a maximize let go of, the handles stand where they stood at rest", async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await ready(app);
			const rest = await handles(page);
			assert.ok(rest.length > 0, 'no handle at rest');
			await page.locator(`${PANE} button.maximize`).click();
			await page.waitForFunction((band) => document.querySelector(band).style.getPropertyValue('--zoom') !== '1', BAND);
			await page.locator(`${PANE} button.maximize[aria-label^="restore"]`).click();
			await unstretched(page, 'after the restore');
			await app.idle();
			assert.deepEqual(await handles(page), rest);
			assert.deepEqual(app.errors, []);
		},
		{ viewport: { width: 1280, height: 900 }, prepare: (context) => context.addInitScript(draft, beside) }
	);
});
