// A delete from the tail is one moment (da_s9g93cv5): the row, the input bar and the output bar change together.
//
// vividn, 2026-12-29: «Do you see how long it takes to happen, and how many zwischen states it goes through? This should
// feel instantaneous. It should immediately disappear from tail […] the input and output bar should also update
// simultaneously», «sweep the input bar out to the right and then the incoming entry on the output bar sweeps in from
// the right, and we have it be right aligned again».
//
// Every process takes `SLOW` ms more, spent in the worker, so what waits for a read shows as frames between.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { inWorker, ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { fold, unfold } from './support/bar.mjs';

before(startApp);
after(stopApp);

const SLOW = 80;
const SLOWLY = `
	const instantiate = WebAssembly.instantiate;
	WebAssembly.instantiate = async function (module, imports) {
		const wasi = imports?.wasi_snapshot_preview1;
		const get = wasi?.args_get;
		if (get) wasi.args_get = (...at) => {
			for (const end = performance.now() + ${SLOW}; performance.now() < end; );
			return get(...at);
		};
		return instantiate.call(this, module, imports);
	};
`;
const TAIL = 'section.pane[data-title="tail"]';
const SCREENS = {
	'375px': { viewport: { width: 375, height: 812 }, device: { isMobile: true, hasTouch: true } },
	'1280px': { viewport: { width: 1280, height: 900 } }
};

/** What each frame drew from here on, until `stop`: the output's words, the tail's rows, the input's line, and what moves. */
const film = (page) =>
	page.evaluate((TAIL) => {
		const frames = (window.__film = []);
		const t0 = performance.now();
		const moving = (sel) => document.getAnimations().some((a) => a.effect?.target?.closest?.(sel) && a.playState === 'running');
		(function shoot() {
			const bar = document.querySelector('.prompt-bar');
			const ghost = bar.querySelector('.ghost');
			frames.push({
				ms: Math.round(performance.now() - t0),
				echo: !!document.querySelector('.last-strip .action, .prompt-bar .reopen .action, .prompt-bar .group:first-child .action')?.closest('.last-strip, .prompt-bar').textContent.includes('DELETE'),
				rows: [...document.querySelectorAll(`${TAIL} tbody tr`)].map((tr) => tr.dataset.hid),
				ghost: ghost && { line: ghost.textContent, opacity: +getComputedStyle(ghost).opacity },
				pills: [...bar.querySelectorAll('.input .pill, .input .spent')].map((p) => p.textContent.trim()),
				pictures: bar.querySelectorAll('.input .pill .window').length,
				swept: moving('.swept'),
				// Not `moving`: its fade is an animation too.
				strip: new DOMMatrix(getComputedStyle(document.querySelector('.last-strip .last') ?? bar).transform).m41 > 0,
				last: !!document.querySelector('.last-strip .last'),
				collapse: moving(`${TAIL} tbody`)
			});
			window.__filming = requestAnimationFrame(shoot);
		})();
	}, TAIL);
const cut = (page) => page.evaluate(() => (cancelAnimationFrame(window.__filming), window.__film));

/** Three coffees, the newest selected in the tail and drawn whole on the bar. */
async function selected(app) {
	const { page } = app;
	for (const hour of ['08', '09', '10']) assert.equal((await app.runLine(`moment coffee -y -t ${hour}:00`)).code, 0);
	await app.reload();
	await app.idle();
	const row = page.locator(`${TAIL} tbody tr`).last();
	await row.click();
	await page.locator('.prompt-bar .pill.hid .window').waitFor();
	await page.waitForFunction(() => document.querySelector('.prompt-bar .pill.hid .label')?.textContent.startsWith('_'));
	await app.idle();
	return row.getAttribute('data-hid');
}

for (const [name, screen] of Object.entries(SCREENS))
	for (const reducedMotion of ['no-preference', 'reduce'])
		test(`at ${name}, ${reducedMotion === 'reduce' ? 'with reduced motion' : 'with motion'}: the row and the line go in the frame the echo comes`, async (t) => {
			await withApp(async (app) => {
				const { page } = app;
				const hid = await selected(app);
				await film(page);
				await page.locator(`${TAIL} .tools [data-command="delete"]`).click();
				await page.waitForFunction(() => window.__film.some((f) => f.echo));
				await app.idle();
				await page.waitForTimeout(400);
				const frames = await cut(page);

				const first = (is) => frames.findIndex(is);
				const echo = first((f) => f.echo);
				const gone = first((f) => !f.rows.includes(hid));
				const empty = frames.findLastIndex((f) => f.ghost || f.pills.length) + 1;
				const pressed = first((f) => f.ghost);
				t.diagnostic(`from the tap's ghost: echo ${frames[echo].ms - frames[pressed].ms} ms, row gone ${frames[gone].ms - frames[pressed].ms} ms, bar empty ${frames[empty]?.ms - frames[pressed].ms} ms`);
				const looks = [...new Set(frames.slice(pressed).map((f) => JSON.stringify([f.ghost, f.pills, f.pictures])))];
				t.diagnostic(`the bar's looks: ${looks.join(' | ')}`);
				assert.ok(Math.abs(gone - echo) <= 1, `the row went ${gone - echo} frames after the echo`);
				assert.ok(Math.abs(empty - echo) <= 1, `the bar emptied ${empty - echo} frames after the echo`);
				assert.ok(frames.slice(gone).every((f) => !f.rows.includes(hid)), 'the row came back');
				// The line as pressed, then nothing.
				assert.equal(looks.length, 2, `the bar was drawn ${looks.length} ways`);
				for (const what of ['swept', 'collapse', ...(name === '375px' ? ['strip'] : [])])
					assert.equal(frames.some((f) => f[what]), reducedMotion !== 'reduce', `${what} moved, or did not`);
				assert.equal(await page.locator('.swept').count(), 0, 'the swept line is left');
				assert.deepEqual(app.errors, []);
			}, { ...screen, home: ON_COLLECT, reducedMotion, prepare: inWorker(SLOWLY) });
		});

for (const [name, screen] of Object.entries(SCREENS))
	test(`at ${name}, the output bar's newest is at its right end, open too`, async () => {
		await withApp(async (app) => {
			const { page } = app;
			await selected(app);
			await page.evaluate(() => window.datum.run(['moment', 'tea', '-y', '-t', '07:00']));
			await app.idle();
			await page.locator(`${TAIL} .tools [data-command="delete"]`).click();
			const { width } = screen.viewport;
			if (name === '375px') {
				await page.locator('.last-strip .bar-undo').waitFor();
				await page.waitForFunction((width) => width - document.querySelector('.last-strip .bar-undo').getBoundingClientRect().right < 12, width);
			}
			await app.idle();
			await unfold(page);
			await page.waitForFunction(() => {
				const end = document.querySelector('.prompt-bar .roll').getBoundingClientRect().right;
				const groups = [...document.querySelectorAll('.prompt-bar .group')].map((g) => g.getBoundingClientRect());
				return groups.length > 1 && Math.abs(groups[0].right - end) < 1 && groups.every((g, i) => !i || g.right <= groups[i - 1].left);
			});
			if (name !== '375px') return;
			// Closed over it, the strip is back where it stands: only an answer sweeps it in.
			for (const answered of [false, true]) {
				if (answered) {
					await unfold(page);
					await page.evaluate(() => window.datum.run(['moment', 'tea', '-y', '-t', '06:00']));
					await app.idle();
				}
				await film(page);
				await fold(page);
				await page.waitForFunction(() => window.__film.at(-1).last);
				await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
				const back = (await cut(page)).filter((f) => f.last);
				assert.ok(back.length && !back.some((f) => f.strip), `the strip swept in as the output closed${answered ? ', the answer had under it' : ''}`);
			}
		}, { ...screen, home: ON_COLLECT });
	});

// A row datum has yet to say, a log's or a retime's, is its listing's, asked ahead of what else follows a write.
test('a log and a retime: the tail is listed before the bar’s reads and the pictures', async (t) => {
	await withApp(async (app) => {
		const { page } = app;
		await selected(app);
		await page.evaluate(() => window.datum.bar.setPills([]));
		await app.idle();
		for (const argv of [['moment', 'coffee', '-y', '-t', '11:00'], ['retime', '_1', '-y', '-t', '12:00']]) {
			const { order, gap } = await page.evaluate(async ([argv, TAIL]) => {
				const order = [];
				const previous = window.datum.setRunner(async (...asked) => {
					const result = await previous(...asked);
					order.push(asked[0].join(' '));
					return result;
				});
				const look = () => document.querySelector(`${TAIL} tbody`).textContent;
				const [was, last] = [look(), window.datum.bar.last()];
				void window.datum.run(argv);
				const until = async (is) => {
					while (!is()) await new Promise(requestAnimationFrame);
					return performance.now();
				};
				const echoed = await until(() => window.datum.bar.last() !== last);
				const gap = Math.round((await until(() => look() !== was)) - echoed);
				window.datum.setRunner(previous);
				return { order, gap };
			}, [argv, TAIL]);
			t.diagnostic(`${argv[0]}: the tail ${gap} ms after the echo, each process ${SLOW} ms slowed`);
			// `fields` may be under way already, as the write's answer found the queue idle.
			const reads = order.slice(1).filter((a) => a !== 'fields --json');
			assert.ok(reads[0]?.startsWith('tail --json'), `answered: ${order.join(' | ')}`);
			await app.idle();
		}
		assert.deepEqual(app.errors, []);
	}, { ...SCREENS['1280px'], home: ON_COLLECT, prepare: inWorker(SLOWLY) });
});
