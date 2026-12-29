// What the bottom bar's box does after Enter (da-jprg).
//
// vividn: "after hitting enter on a command the command persists in the input
// box for a few seconds, bad UX". It did: the box emptied on Enter and the
// bar put the line BACK when the command landed — a wait that grew with the
// command, so the line reappeared after the reader had looked away and went
// again 1.5s later. Worse, it came back as the input's VALUE, which reads as
// text the reader typed and may edit.
//
// So: a TYPED line never returns to the box. A command the reader did NOT
// type — a collect-widget press, the console — says what it ran as a ghost
// where the placeholder goes, dim, till it answers, when it sweeps out to
// the right (da_s9g93cv5), and is never the value. The assertion that carries this file is `inputValue() ===
// ''` WHILE the ghost is on screen; it is what fails against the old code.
//
// Timing is read off the page, never slept through: the ghost is recorded by
// `app.watchGhosts()`, installed before the press, in the page as it is
// inserted — with the box's value beside it in the same record — so a ghost
// gone before the test's first round trip is read all the same (da-vp0qc).

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp, withApp, seedLines } from './support/app.mjs';
import { along, widgetPane } from './support/layout.mjs';

before(startApp);
after(stopApp);

const DESKTOP = { viewport: { width: 1280, height: 800 } };

// ONE APP for the ghost's own tests (da-6b3dj, sharedApp in
// support/app.mjs). What slows the runner (`slowRunner` installs one, which
// `solo` does not take out) or asks for no motion opens an app of its own.
const shared = sharedApp(DESKTOP);
// `main` as a draft of the CLI widget and the widget bar alone: nothing here
// reads the rest of the day frame, and drawing it costs what a boot did
// (da-m1m9a).
const BAR = JSON.stringify(along('column', widgetPane('repl', 'cli'), widgetPane('bar', 'widgetbar')));
const onBar = (fn) => shared.solo(fn, BAR);

/**
 * Make any command carrying `slowly` take `ms`, through the seam's own
 * extension point — so a test can type into the box while a command it
 * started is still in flight. Everything else runs at its own speed: the
 * frame re-runs every pane on each command, and slowing those too would
 * cost the suite minutes to prove nothing.
 */
async function slowRunner(page, ms) {
	await page.evaluate(
		async ([ms]) => {
			await window.datum.runQuiet(['tail']);
			const previous = window.datum.setRunner(async (argv, ...rest) => {
				if (argv.includes('slowly')) await new Promise((r) => setTimeout(r, ms));
				return previous(argv, ...rest);
			});
		},
		[ms]
	);
}

/** Track `mood` and get its button onto collect. */
async function withMood(app) {
	// Typed, not quiet: a write is what refreshes the bar, a read does not (da-fprk0).
	await seedLines(app, ['setup mood --verb switch --states good,bad']);
	await app.page.locator('.bar [data-field="mood"]').waitFor();
}

/**
 * A press that runs nobody typed: in collect, a field and then one of its
 * states, which logs at once (da-w6437). The run is the state's own word,
 * which runs `change mood <state>` (da-9frv2), so the word is what the ghost
 * says, and the field's and the state's pills go into it.
 */
async function press(page, state = 'good') {
	await page.locator('.bar [data-field="mood"]').click();
	await page.locator(`.bar [data-state="${state}"]`).click();
}

/**
 * What `saw` (from `app.watchGhosts()`) recorded of the ghost reading
 * `line`: every value the box held while it was up — the claim is that the
 * two are true AT THE SAME TIME, so each record pairs them — and its `look`
 * as it was inserted.
 */
const ghostOf = async (saw, line) => {
	const ghosts = (await saw(line)).filter((g) => g.line === line);
	return { values: [...new Set(ghosts.map((g) => g.value))], look: ghosts[0].look };
};

const gone = (page) => page.waitForFunction(() => !document.querySelector('.prompt-bar .ghost'));

describe('the bar after Enter', () => {
	test('a typed line is gone on Enter and does not come back when the command lands', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await slowRunner(page, 700);
			const input = page.locator('.prompt-bar input');
			const echoes = await page.locator('.cli .echo').count();

			await input.fill('occur slowly');
			await input.press('Enter');
			// Empty at once — a shell consumes the line it is given.
			assert.equal(await input.inputValue(), '');

			// And still empty when the command finally lands, which is the
			// moment the old code refilled it.
			await page.waitForFunction((n) => document.querySelectorAll('.cli .echo').length > n, echoes);
			await app.idle();
			assert.equal(await input.inputValue(), '');
			assert.equal(await page.locator('.prompt-bar .ghost').count(), 0, 'a typed line ghosted');

			// Recall is untouched: what was typed is still an Up away.
			await input.press('ArrowUp');
			assert.equal(await input.inputValue(), 'occur slowly');
		}, DESKTOP);
	});

	test('a line typed while a command is in flight is not overwritten, by the command or by a press', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await seedLines(app, ['setup coffee --verb occur']);
			await page.locator('.bar [data-field="coffee"]').waitFor();
			await slowRunner(page, 700);
			const input = page.locator('.prompt-bar input');
			const echoes = await page.locator('.cli .echo').count();

			await input.fill('occur slowly');
			await input.press('Enter');
			// The reader starts the next line before the last one is done.
			await input.fill('occur half-typed');
			// A press lands in the middle of it, too: `occur` is pending on
			// the line, so a point's tap runs it at once.
			await page.locator('.bar [data-field="coffee"][data-act="run"]').click();

			await page.waitForFunction(
				(n) => document.querySelectorAll('.cli .echo').length > n + 1,
				echoes
			);
			await app.idle();
			assert.equal(await input.inputValue(), 'occur half-typed');
			// And the ghost keeps out of the way of a box with text in it.
			assert.equal(await page.locator('.prompt-bar .ghost').count(), 0);
		}, DESKTOP);
	});
});

describe('the ghost', () => {
	test('a press shows the argv it ran without it becoming the input’s value, and is gone once it answers', async () => {
		await onBar(async (app) => {
			const { page } = app;
			await withMood(app);

			const saw = await app.watchGhosts();
			await press(page);
			const { values, look } = await ghostOf(saw, 'good');
			assert.deepEqual(values, [''], 'the press became the input’s value');

			// Dimmer than a typed line, and brighter than the placeholder it
			// stands in for: read off the page, both.
			assert.notEqual(look.shade, look.typed, 'the ghost is as bright as a typed line');
			assert.notEqual(look.shade, look.placeholder, 'the ghost is as dim as the placeholder');

			await gone(page);
			assert.equal(await page.locator('.prompt-bar input').inputValue(), '');
		});
	});

	test('the ghost is up at the press, before the command lands, and stands till it does, then sweeps out', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await slowRunner(page, 700);
			const echoes = await page.locator('.cli .echo').count();

			// vividn: "~1.5 s later, finally the ghost text of the command
			// *finally* appears" (da-jrozq). The CLI widget's echoes counted as the
			// ghost is inserted: none new, so the command was still in flight.
			// And it stands whole till the answer, however slow, a copy of it
			// sweeping out in the frame the answer is drawn.
			const saw = await app.watchGhosts();
			const swept = await page.evaluate(async () => {
				const frames = [];
				let answered = false;
				void window.datum.run(['occur', 'slowly']).then(() => (answered = true));
				while (!answered) {
					await new Promise(requestAnimationFrame);
					const [ghost, copy] = ['.prompt-bar .ghost', '.swept .ghost'].map((s) => document.querySelector(s));
					frames.push(ghost ? +getComputedStyle(ghost).opacity : copy?.textContent);
				}
				return [...new Set(frames)];
			});
			assert.deepEqual(swept, [1, 'occur slowly']);
			const { look } = await ghostOf(saw, 'occur slowly');
			assert.equal(look.echoes, echoes, 'the ghost waited for the command to land');
			await page.waitForFunction(() => !document.querySelector('.swept'));
		}, DESKTOP);
	});

	test('a second press shows its own line — never two at once', async () => {
		await onBar(async (app) => {
			const { page } = app;
			await withMood(app);

			const saw = await app.watchGhosts();
			await press(page);
			assert.deepEqual((await ghostOf(saw, 'good')).values, ['']);
			await press(page, 'bad');
			const ghosts = await saw('bad');
			assert.deepEqual([...new Set(ghosts.map((g) => g.count))], [1], 'two ghosts at once');
		});
	});

	test('a keystroke takes the ghost away at once — the box is the reader’s', async () => {
		await withApp(async (app) => {
			const { page } = app;
			// Slow, so what takes the ghost is the key and not the answer.
			await slowRunner(page, 3000);
			const input = page.locator('.prompt-bar input');
			await page.evaluate(() => void window.datum.run(['occur', 'slowly']));
			await page.locator('.prompt-bar .ghost').waitFor();
			// A key that types nothing, so what clears the ghost is the
			// keystroke itself and not the box turning non-empty.
			await input.press('ArrowLeft');
			await gone(page);
			assert.notEqual((await page.evaluate(() => window.datum.bar.last()?.line)) ?? '', 'occur slowly', 'the command had answered');
			assert.equal(await input.inputValue(), '');
		}, DESKTOP);
	});

	test('the console ghosts too: a command nobody typed says what it ran', async () => {
		await onBar(async (app) => {
			const { page } = app;
			// Watched from before the call: the ghost is up from it till
			// the answer, and a wait begun after it — even one round trip
			// after — can begin after the ghost has gone (da-pzfdz, da-ohoei).
			const saw = await app.watchGhosts();
			await page.evaluate(() => void window.datum.run(['occur', 'tea']));
			assert.deepEqual((await ghostOf(saw, 'occur tea')).values, [''], 'the console\'s command became the input\'s value');
			await app.idle();
		});
	});

	test('no motion asked for, no sweep: the ghost is shown and then removed', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await withMood(app);

				const saw = await app.watchGhosts();
				await press(page);
				const { values, look } = await ghostOf(saw, 'good');
				assert.deepEqual(values, ['']);
				assert.equal(look.animations, 0);
				await gone(page);
				assert.equal(await page.locator('.swept').count(), 0, 'the ghost sweeps for a reader who asked for no motion');
			},
			{ ...DESKTOP, reducedMotion: 'reduce' }
		);
	});
});
