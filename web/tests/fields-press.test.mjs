// What a press on a collect-widget chip does (da-c7u8): the argv it runs,
// or the line it leaves in the prompt for a person to finish.
//
// The five: `fields` (the pure logic, and the widget as it is drawn),
// `fields-press` (what a press runs), `fields-fit` (at a screen's size,
// and its ink), `fields-box` (the pane's own box) and `fields-states` (a
// state field's states). There was a sixth, `fields-bubbles`, over the
// hold panel's `-t` / `dur` bubbles; da-e78x6 removed the panel and the
// file with it. What more than one of them needs is
// `./support/fields.mjs`; a helper one file uses stays in that file.
//
// Budget (da-lt0k): on node 22 a FILE was the test `run()` timed
// (da-l5k9e: CI now runs node 24), so 120 s was this file's whole budget — `before(startApp)`, the
// Chromium it launches, and every test in it. One file held all of this,
// reached 32 tests, and `test timed out after 120000ms` took main's Web
// job red on four of five pushes; a cancelled file hides every other
// file's failures behind it. Measured node 22, at concurrency 3 on the
// 24-core build box under a load average of 95: fields 47s, press 60s,
// fit 63s, states 53s, box 36s (and bubbles, now gone, 35s) — the one
// file was 215s serial. A group that costs a minute wants a file of its own, not another
// `describe` in one of these.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import { BLUE, CLEAR, FIXTURE, type, untilFieldStyle } from './support/fields.mjs';
import { FIELD_FORM, declared, nameField, openField, setupCommand } from './support/field.mjs';
import { fold, unfold } from './support/bar.mjs';

describe('a press', () => {
	before(startApp);
	after(stopApp);

	// ONE APP for the file (da-6b3dj, sharedApp in support/app.mjs): `solo`
	// empties the database each test wrote, and the CLI widget is read from its end.
	const shared = sharedApp();

	// da-emze's bug, as da-c8mh settles it. A colour needs a spec to live
	// in, and the spec used to be minted with `moment` — so colouring a
	// start/stop field turned it into a one-tap moment button. A colour is
	// still not a verb: `track --color` takes the verb the LOG implies and
	// writes it, so the button stays a block, and an explicit verb changes it.
	test('colouring a start/stop field leaves it a block; naming a verb is what changes it', async () => {
		// The shape is on the chip as its class, so the wait is for the bar
		// to have caught up with the command — not for a beat to have gone by.
		const untilShape = (page, kind) =>
			page.waitForFunction(
				(k) => document.querySelector('.bar [data-field="sleep"]')?.classList.contains(k),
				kind
			);
		await shared.solo(async (app) => {
			const { page } = app;
			for (const line of ['start sleep -t -60', 'end sleep -t -1', 'track sleep --color #0000ff']) await type(page, line);
			await untilFieldStyle(page, 'sleep', 'borderTopColor', BLUE);
			assert.equal(JSON.parse((await app.run(['setup', 'sleep', '--json'])).stdout).verb, 'start');

			await untilShape(page, 'onoff');

			await type(page, 'end sleep');
			await type(page, 'setup sleep --verb moment');
			await untilShape(page, 'moment');
		});
	});

	// The form is tests/track.test.mjs's; what belongs here is that the field
	// it declares is the field the bar then draws.
	test('a new field asks for the verb and writes it', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await openField(page);
			const modal = page.locator(FIELD_FORM);
			await nameField(page, 'sleep');
			assert.deepEqual(await modal.locator('.verb[aria-checked="true"]').evaluateAll((all) => all.map((b) => b.dataset.verb)), ['occur'], 'not «moment» chosen for them');

			await modal.locator('button[data-verb="start"]').click();
			await setupCommand(page);
			await page.locator('.bar button[data-field="sleep"]').waitFor();
			const { line, spec } = declared((await app.echoes()).at(-1));
			assert.equal(line, 'setup sleep --from-json --track');
			assert.equal(spec.verb, 'start');
			assert.equal(JSON.parse((await app.run(['setup', 'sleep', '--json'])).stdout).verb, 'start');
		});
	});

	// A bare tap opens a field (da-w6437); a tap under a pending verb runs it.
	test('a press under a pending verb runs it, with the bar’s pills after it', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			for (const line of FIXTURE) await type(page, line);
			// A second between the steps: the clock is held (da-ydao), and
			// the newest row is only the newest at an instant of its own.
			await app.clock.forward(1000);
			const saw = await app.watchGhosts();
			await page.locator('.prompt-bar input').fill('moment ');
			await page.locator('.bar [data-field="coffee"][data-act="run"]').click();
			// Ghosted beside the prompt, not typed into it (da-jprg) — read
			// off a watch begun before the press, since a slow press can
			// outlast the ghost (da-ehpe5).
			await saw('moment coffee');
			// The bar's row one once the press has landed, its echo with its
			// receipt, the entry's shape and hid (da-hxjrk): FIXTURE's last line
			// left a receipt there too, so a wait
			// for one passed before the press did, and said nothing of what
			// stood there when it did not (da-v5ote).
			await app.idle();
			// The output, which every load starts closed and the press closes (da_u6ng35af).
			await unfold(page);
			const row = page.locator('.prompt-bar .group:first-child');
			assert.match(await row.locator('.echo').innerText(), /❯ moment coffee$/);
			assert.match(await row.locator('.receipt').textContent(), /^\s*MOMENT · \w+/);
			assert.equal(await row.locator('.step button').count(), 1);
			assert.equal((await app.tailRows()).rows.at(-1).field, 'coffee');
			// Put away again: it pops over the fields the next presses are on.
			await fold(page);

			await type(page, 'start work');
			await untilFieldStyle(page, 'work', 'backgroundColor', BLUE);
			await app.clock.forward(1000);
			await page.locator('.prompt-bar input').fill('end ');
			await page.locator('.bar [data-field="work"][data-act="run"]').click();
			await untilFieldStyle(page, 'work', 'backgroundColor', CLEAR);
			assert.equal((await app.echoes()).at(-1), 'end work');
			await app.idle();
			const ended = (await app.tailRows()).rows.at(-1);
			assert.deepEqual([ended.field, ended.state], ['work', false]);

			const seen = await app.spyOnRunner();
			await page.evaluate(() => window.datum.bar.setPills([{ id: 'when', text: '-t 09:00', kind: 'time' }]));
			await page.locator('.prompt-bar input').fill('moment ');
			await page.locator('.bar [data-field="coffee"][data-act="run"]').click();
			await page.waitForFunction(() => window.__datumSeen.some((a) => a[0] === 'moment'));
			// No `--show json`: the echo is asked for in the env (da-vx31e).
			assert.deepEqual((await seen()).find((a) => a[0] === 'moment'), [
				'moment',
				'coffee',
				'-t',
				'09:00'
			]);
		});
	});

	// da-9frv2 (vividn, 2026-12-02: «let's collapse to just the field alias
	// (just "smoke"), so what someone would type»): a press under no pending
	// command runs the shortest line that does the same, by the CLI's own
	// aliases, and the entry records it as its input. A word a user alias
	// took runs the whole command, which still logs the field pressed.
	test('a press runs the field’s own word, and the entry records it', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			for (const line of [
				'setup smoke --kind moment',
				'setup work --verb start --color #0000ff',
				'setup posture --verb switch --states ochair,stand',
				'setup tea --kind moment',
				'alias set tea "moment smoke"'
			])
				await type(page, line);
			await page.locator('.bar [data-field="tea"]').waitFor();
			/** Press, then the echo it left and the input its entry records. */
			const pressed = async (locator, field) => {
				const before = (await app.echoes()).length;
				await app.clock.forward(1000);
				await page.locator(locator).click();
				await page.waitForFunction((n) => document.querySelectorAll('.cli .echo').length > n, before);
				await app.idle();
				const row = (await app.tailRows()).rows.at(-1);
				assert.equal(row.field, field);
				const why = (await app.run(['why', row.hid])).stdout;
				return [(await app.echoes()).at(-1), /raw_input:\s+(.*)$/m.exec(why)?.[1], row.state];
			};

			assert.deepEqual(await pressed('.bar [data-field="smoke"][data-act="run"]', 'smoke'), ['smoke', 'smoke', null]);
			assert.deepEqual(await pressed('.bar [data-field="work"][data-act="run"]', 'work'), ['work', 'work', true]);
			await untilFieldStyle(page, 'work', 'backgroundColor', BLUE);
			// No word stands for `off work` since `<field>e` went (da-oklbf).
			assert.deepEqual(await pressed('.bar [data-field="work"][data-act="run"]', 'work'), ['off work', 'off work', false]);

			await page.locator('.bar [data-field="posture"]').click();
			assert.deepEqual(await pressed('.bar [data-state="ochair"]', 'posture'), ['ochair', 'ochair', 'ochair']);
			assert.equal(await page.locator('.prompt-bar .pill').count(), 0, 'the pills the word stands for stayed');

			assert.deepEqual(await pressed('.bar [data-field="tea"][data-act="run"]', 'tea'), ['moment tea', 'moment tea', null]);
		});
	});

	// ⛔ THE ROUTE THAT REPLACES THE HOLD PANEL (da-e78x6). The panel's `-t`
	// and `dur` bubbles were one way to put a time and a length on a press;
	// removing it leaves the bar's own pills, which the time cursor mints
	// from a click or a drag on any drawn picture (#lib/cursor.ts) and which
	// a person can also type. The test above shows a TIME reaching a press;
	// this shows a LENGTH, and the two together, on the field pill's own
	// field — because "you can still set it, just elsewhere" is a claim
	// about a path that has to be walked, not asserted.
	test('a length pill, and a time with it, ride into the press the widget composes', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			for (const line of FIXTURE) await type(page, line);
			await untilFieldStyle(page, 'work', 'backgroundColor', CLEAR);

			const seen = await app.spyOnRunner();
			// What a drag in the nowview leaves on the bar (nowpoint.test.mjs):
			// an instant and the span that ENDS at it (da-zwct), the length
			// said with its unit alone (da-g2ruk) and put on the line keyed.
			await page.evaluate(() =>
				window.datum.bar.setPills([
					{ id: 'when', text: '-t 09:00', kind: 'time' },
					{ id: 'span', text: '30m', kind: 'dur' }
				])
			);
			// A duration leaves the fields a length can be spent on (da-qu16),
			// and `work` is a block, so it is still there to press.
			await page.locator('.prompt-bar input').fill('start ');
			await page.locator('.bar [data-field="work"][data-act="run"]').click();
			await page.waitForFunction(() => window.__datumSeen.some((a) => a[0] === 'start'));
			assert.deepEqual((await seen()).find((a) => a[0] === 'start'), [
				'start',
				'work',
				'-t',
				'09:00',
				'dur=30m'
			]);

			// And it LANDED as that block: 09:00 is the end, the half hour
			// before it is the span (da-zwct).
			await app.idle();
			const stored = (await app.entries()).find((e) => e.field === 'work');
			assert.match(stored.at.utc, /T09:00/, JSON.stringify(stored.at));
			assert.equal(stored.dur, 'PT30M', JSON.stringify(stored.dur));
		});
	});

	// A pill kept from before da-g2ruk says `dur=25m`. Locked, it comes back
	// on a reload (da-1py00) as a length all the same: by its kind it leaves
	// the blocks, and its text, keyed already, goes on the line once.
	test('a locked `dur=25m` pill from an old session still reads as a length', async () => {
		// Its own app: it reloads, and leaves a pill in this device's storage.
		await withApp(async (app) => {
			const { page } = app;
			for (const line of FIXTURE) await type(page, line);
			await page.evaluate(() =>
				localStorage.setItem('datum.bar.pills.v1', JSON.stringify([{ id: 'span', kind: 'dur', text: 'dur=25m' }]))
			);
			await app.reload();
			await page.locator('.bar [data-field="coffee"]').waitFor({ state: 'detached' });
			assert.deepEqual(await page.evaluate(() => window.datum.bar.pills().map((p) => [p.kind, p.text])), [['dur', 'dur=25m']]);

			const seen = await app.spyOnRunner();
			// Under `start`: a bare tap only opens the field (da-w6437).
			await page.locator('.prompt-bar input').fill('start ');
			await page.locator('.bar [data-field="work"][data-act="run"]').click();
			await page.waitForFunction(() => window.__datumSeen.some((a) => a[0] === 'start'));
			assert.deepEqual((await seen()).find((a) => a[0] === 'start'), ['start', 'work', 'dur=25m']);
			await app.idle();
			assert.equal((await app.entries()).find((e) => e.field === 'work').dur, 'PT25M');
		});
	});

	test('a record fills the prompt with its line, focused, and runs nothing', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			for (const line of FIXTURE) await type(page, line);
			// The bar draws FIXTURE's last field, `untracked`, a beat after its
			// echo, and `note` moves 123px right when it does (da-z8fpu): a
			// click whose down and up straddle that lands on no button.
			await app.idle();
			const echoes = (await app.echoes()).length;
			await page.locator('.bar [data-field="note"]').click();
			await page.waitForFunction(() => {
				const input = document.querySelector('.prompt-bar input');
				return input.value === 'record note ' && document.activeElement === input;
			});
			assert.equal((await app.echoes()).length, echoes);
		});
	});

	// da-py5w: the comment is prose — only the person can type it. A button
	// in the hold panel used to put `note coffee ` in the bar to save the
	// first two words; da-e78x6 removed the panel, and NOTHING REPLACED
	// THAT BUTTON — `note` is typed whole now, and deliberately stayed off
	// the commands widget (see `COMMANDS` in #lib/commands.ts: a `note `
	// prefill beside a field pill composes the wrong command once the
	// comment's words are typed after it). So this is the route that
	// remains, and it is the half that was always the point: `note` routes
	// the bare words that follow into the comment, no quotes and no `-C`.
	test('`note <field> <words>` typed in the bar puts the words in the comment', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			for (const line of FIXTURE) await type(page, line);
			const echoes = (await app.echoes()).length;

			// No field button is pressed at all: there is no press that gets
			// here any more, which is the claim as much as the comment is.
			assert.equal(await page.locator('.bar .panel').count(), 0);

			const input = page.locator('.prompt-bar input');
			await input.fill('note coffee too strong');
			await input.press('Enter');
			await page.waitForFunction((n) => document.querySelectorAll('.cli .echo').length > n, echoes);

			assert.equal((await app.echoes()).at(-1), 'note coffee too strong');
			await app.idle();
			const stored = (await app.entries()).find((e) => e.field === 'coffee');
			assert.deepEqual(stored.data, { comment: ['too strong'] });
		});
	});
});
