// A reload always reaches the panes, or says why not (da-89kom).
//
// vividn, 2026-10-07: «after connecting a mobile web browser to a sync chain
// generated on desktop, and refreshing, the mobile view gets hung up on
// "opening database..." I'm completely unable to proceed from here».
//
// One wait on the way to the panes has no deadline and no word: the files'
// Web Lock, which another tab of the site may hold for as long as it likes — a
// tab the phone froze in the background mid-burst would hold it for good
// (suspected; headless Chromium never froze one). The page cannot take the
// files from it, so it names the wait and the way out.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { devices } from 'playwright';
import { ready, startApp, stopApp, withApp } from './support/app.mjs';
import { countOf, relayed, startRelay, verifyOf, withWallClock } from './support/sync.mjs';

const PHONE = { device: devices['Pixel 7'], home: null };

let relay;
before(async () => {
	await startApp();
	relay = await startRelay();
});
after(async () => {
	await relay?.stop();
	await stopApp();
});

test('a phone joins a chain a desktop made, reloads, and reaches its panes with its data', async () => {
	await withWallClock(
		async (desk) => {
			await withWallClock(
				async (phone) => {
					await desk.run(['occur', 'left', '-t', '0800']);
					await phone.run(['occur', 'right', '-t', '0900']);
					const link = await desk.page.evaluate(
						async () => `${location.origin}/sync/join#${await window.datum.sync.offer('datum')}`
					);
					await phone.goto(link);
					const card = phone.page.locator('.card.join');
					// It holds an entry of its own, so a new database is offered: this one is chosen (da-bedyz).
					await card.getByLabel('Join with').selectOption('datum');
					await card.getByRole('button', { name: 'Join', exact: true }).click();
					await card.locator('.done').waitFor();

					await phone.reload();
					assert.equal(await countOf(phone, 'left'), 1);
					assert.equal(await countOf(phone, 'right'), 1);
					assert.equal(await verifyOf(phone), await verifyOf(desk));
				},
				{ prepare: relayed(relay), ...PHONE }
			);
		},
		{ prepare: relayed(relay) }
	);
});

/** `tab` takes the files' lock and keeps it, as a frozen tab does, until `window.letGo()`. */
const holdFiles = (tab) =>
	tab.page.evaluate(
		() =>
			new Promise((taken) =>
				navigator.locks.request('datum-cli-files', () => {
					taken();
					return new Promise((resolve) => (window.letGo = resolve));
				})
			)
	);

// The line names the other tab, and counts the seconds.
const BLOCKED = /\btab\b.* \d+ s$/;

test('another tab holding the files: the line says so, and the page opens once it lets go', async () => {
	await withApp(async (other) => {
		await other.run(['occur', 'kept']);
		const phone = await other.newTab();
		// The waiting line, frame by frame, from the reload on.
		await phone.page.context().addInitScript(() => {
			const said = (window.__said = []);
			const tick = () => {
				said.push(document.querySelector('.waiting')?.textContent.replace(/\s+/g, ' ').trim() ?? null);
				if (!document.querySelector('.prompt-bar input:not([data-starting])')) requestAnimationFrame(tick);
			};
			tick();
		});
		await holdFiles(other);
		await phone.page.reload();
		const line = phone.page.locator('.waiting');
		await line.filter({ hasText: BLOCKED }).waitFor();
		// Starting, and taking input all the same (da-xlbte).
		assert.equal(await phone.page.locator('.prompt-bar input[data-starting]').isEditable(), true);

		await other.page.evaluate(() => window.letGo());
		await ready(phone.page);
		assert.equal(await line.count(), 0);
		assert.equal(await countOf(phone, 'kept'), 1);
		// Up from its first frame to the answer, with no blink as the words
		// change from «Opening your data…» (kimi-k3 on #493).
		const said = await phone.page.evaluate(() => window.__said);
		const shown = said.slice(said.findIndex(Boolean), said.findLastIndex(Boolean) + 1);
		assert.ok(shown.some((l) => BLOCKED.test(l)), JSON.stringify([...new Set(said)]));
		assert.equal(shown.indexOf(null), -1, `the line went and came back: ${JSON.stringify([...new Set(said)])}`);

		// And on a page already open, a command waits, and the line says that.
		await holdFiles(other);
		const counted = phone.run(['count', 'kept']);
		await line.filter({ hasText: BLOCKED }).waitFor();
		await other.page.evaluate(() => window.letGo());
		assert.equal((await counted).stdout, '1');
		await line.waitFor({ state: 'detached' });
	}, PHONE);
});

// da-3oe4q: `left: 50%` left a shrink-to-fit box half the phone to fit in, so
// this line took four rows and more, with `s` alone on the last of a count.
test('on a phone the waiting line takes the width, a rem short of each edge, and a count stays with its unit', async () => {
	await withApp(
		async (other) => {
			const phone = await other.newTab();
			await holdFiles(other);
			const counted = phone.run(['count']);
			try {
				const line = phone.page.locator('.waiting');
				await line.filter({ hasText: BLOCKED }).waitFor();
				// Fifteen seconds on, with none spent: the count is two digits.
				await phone.page.evaluate(() => {
					const real = performance.now.bind(performance);
					performance.now = () => real() + 15000;
				});
				await line.filter({ hasText: /\b\d\d s$/ }).waitFor();

				const box = await line.boundingBox();
				assert.ok(box.width > 390 / 2, `${box.width}px of a 390px screen`);
				const margins = [box.x, 390 - box.x - box.width];
				assert.ok(margins.every((margin) => margin >= 16), `${margins.join('px and ')}px from the edges`);

				// A pixel short of the width the whole line takes, the last word
				// must move down, whatever the font: which at any phone's width the
				// wrap may simply not make it do.
				const squeezed = await line.evaluate((el) => {
					el.style.maxWidth = 'none';
					el.style.width = 'max-content';
					const { width, height } = el.getBoundingClientRect();
					el.style.width = `${width - 1}px`;
					return { wrapped: el.getBoundingClientRect().height > height, rows: el.querySelector('.seconds').getClientRects().length };
				});
				assert.ok(squeezed.wrapped, 'the squeeze moved nothing, so it tested no wrap');
				assert.equal(squeezed.rows, 1, 'the count broke across lines');
			} finally {
				await other.page.evaluate(() => window.letGo());
				await counted;
			}
		},
		{ ...PHONE, viewport: { width: 390, height: 844 }, resize: true }
	);
});

// A boot that never becomes ready fails naming what it waited on (da-hqpe7):
// on CI one sat 30 s short of an enabled prompt, and its bare TimeoutError
// said nothing more. Here the database worker's script is never answered.
test('a boot that never becomes ready says what it was waiting on', async () => {
	const prepare = async (context) => {
		// The hang-stop shortened for this test alone: the wait is the subject.
		context.setDefaultTimeout(3000);
		await context.route('**/db.worker-*', () => {});
	};
	await assert.rejects(withApp(() => {}, { prepare }), (e) => {
		assert.match(e.message, /Timeout/);
		assert.match(e.message, /the boot: shows "[^"]+"/);
		assert.match(e.message, /unanswered \S+\/db\.worker-/);
		// And how far it got, and when (da-lw42s): «shows null» alone was a
		// slow box and a silent stall both.
		assert.match(e.message, /the page answers at \d+ ms/);
		assert.match(e.message, /shell drawn, seam installed, prompt starting/);
		assert.match(e.message, /last request answered at \d+ ms/);
		return true;
	});
});

// So does a reload's (da-11oeu): CI's sighting was `app.reload` in a seed,
// whose `ready` went round the watch. Here another tab holds the files.
test('a reload that never becomes ready says what it was waiting on', async () => {
	await withApp(async (other) => {
		const phone = await other.newTab();
		await holdFiles(other);
		phone.page.setDefaultTimeout(3000);
		try {
			await assert.rejects(phone.reload(), (e) => {
				assert.match(e.message, /Timeout/);
				assert.match(e.message, /the boot: shows "[^"]+"/);
				assert.match(e.message, /prompt starting/);
				assert.match(e.message, /locks held datum-cli-files/);
				return true;
			});
		} finally {
			await other.page.evaluate(() => window.letGo());
		}
	});
});

// A boot whose modules did not load reloads once (da-13r7d): on CI two of
// start's chunks came back ERR_ABORTED, nothing mounted, and the page sat
// blank until `ready` timed out 30 s later. Here the first two chunks asked
// for are aborted, as the service worker stopped mid-answer aborts them.
const documents = (page) => {
	const loads = [];
	page.on('request', (r) => r.isNavigationRequest() && loads.push(r.url()));
	return loads;
};

test('a boot whose modules failed to load reloads once and comes up', async () => {
	let chunks = 0;
	let loads;
	const prepare = async (context) => {
		context.on('page', (page) => (loads ??= documents(page)));
		await context.route('**/_app/immutable/chunks/*.js', (route) =>
			chunks++ < 2 ? route.abort('aborted') : route.continue()
		);
	};
	await withApp(async (app) => {
		assert.ok(chunks > 2, `${chunks} chunk requests: the first two aborted, and none asked for after them`);
		assert.equal(loads.length, 2, JSON.stringify(loads));
		assert.deepEqual(app.errors, []);
	}, { prepare });
});

test('a boot whose modules never load reloads once, then says which import failed', async () => {
	let loads;
	const prepare = async (context) => {
		context.setDefaultTimeout(3000);
		context.on('page', (page) => (loads ??= documents(page)));
		await context.route('**/_app/immutable/chunks/*.js', (route) => route.abort('aborted'));
	};
	await assert.rejects(withApp(() => {}, { prepare }), (e) => {
		assert.match(e.message, /shell absent/);
		assert.match(e.message, /threw TypeError: [^;]*dynamically imported module: \S+\/entry\/start\./);
		return true;
	});
	assert.equal(loads.length, 2, JSON.stringify(loads));
});

// However long a failure takes (vremya's review): a guard by time let a boot
// failing past 10 s through every time, and reload forever. Each chunk fails
// 10.5 s after it is asked for, so a third load would come at ~21 s.
test('a boot whose modules fail slowly still reloads only once', async () => {
	let loads;
	const prepare = async (context) => {
		context.on('page', (page) => (loads ??= documents(page)));
		await context.route('**/_app/immutable/chunks/*.js', async (route) => {
			await new Promise((resolve) => setTimeout(resolve, 10500));
			await route.abort('aborted');
		});
	};
	await assert.rejects(withApp(() => {}, { prepare }), (e) => {
		assert.match(e.message, /threw TypeError: [^;]*dynamically imported module: \S+\/entry\/start\./);
		return true;
	});
	assert.equal(loads.length, 2, JSON.stringify(loads));
});

// A route handler still waiting when its test ends raises nothing after it
// (da-y87co): on CI a `route.fetch` timed out 30 s after syncaccount's tests
// had passed, and the unhandledRejection failed the file.
test('a route handler still waiting when its test ends fails nothing after it', async () => {
	const late = [];
	const hear = (e) => late.push(e);
	process.on('unhandledRejection', hear);
	let release, reached;
	const held = new Promise((r) => (release = r));
	const asked = new Promise((r) => (reached = r));
	const prepare = (context) =>
		context.route('https://late.test/**', async () => {
			reached();
			await held;
			throw new Error('a handler that outlived its test');
		});
	try {
		await withApp(async (app) => {
			await app.page.evaluate(() => void fetch('https://late.test/x').catch(() => {}));
			await asked;
		}, { prepare });
		release();
		await new Promise((r) => setTimeout(r, 500));
		assert.deepEqual(late, []);
	} finally {
		process.off('unhandledRejection', hear);
	}
});
