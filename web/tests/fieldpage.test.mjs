// A field's own page (da_27n2qu6u), laid out by da_8g2p3r0q: the tail alone, no time section; under it the
// field's log buttons, the primary at the left with its time and length controls (da_pa0neew3), and one
// button per alias of the person's that logs to it; with a tail row selected, the entry's commands instead; at
// the foot Analyze, Appearance, Data and Aliases, each opening in the widget in the page's place (da_pdggtk45). The default log button is the primary one (da_aehsgw3w).

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { HELD_AT, startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const W = '.host[data-widget="fieldlist"]';

test("a field's page: the tail, its log, alias and entry buttons, and the foot buttons", async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			for (const line of [
				'change mood happy -y -t 08:00',
				'change mood sad -y -t 09:00',
				'moment coffee -y -t 09:00',
				'on sleep -y -t 22:00',
				// Its own time: the page's clock is held still, and a second coffee at the first's instant is the same entry.
				'alias set cof "moment coffee -y -t 11:00"',
				'alias set nap "on sleep"',
				// A flag before its field: the field is the first word after the command that is one.
				'alias set early "moment -y -t 07:00 coffee"'
			])
				assert.equal((await app.runLine(line)).code, 0, line);
			await app.redraw();
			const open = async (field) => {
				const back = page.locator(`${W} [data-field-page] .back`);
				if (await back.count()) await back.click();
				await page.locator(`${W} button.row[data-field="${field}"]`).click();
				await page.locator(`${W} [data-field-page="${field}"]`).waitFor();
			};
			const listed = (attr) => page.locator(`${W} [data-acts] [${attr}]`).evaluateAll((all, attr) => all.map((b) => b.getAttribute(attr)), attr);
			const aliases = () => until(() => listed('data-alias'), (a) => a.length > 0).catch(() => listed('data-alias'));

			await open('sleep');
			assert.deepEqual(await listed('data-log'), ['off', 'on']);
			const markOf = (log) => page.locator(`${W} [data-log="${log}"] button`).getAttribute('data-glyph');
			assert.deepEqual([await markOf('on'), await markOf('off')], ['■', '□']);
			assert.equal(await page.locator(`${W} [data-kind="start"] .glyph`).innerText(), '■', 'the ON/OFF kind');
			// da_aehsgw3w: no Entries; the configure buttons after the actions; the default (sleep is on: off) primary and largest.
			assert.equal(await page.locator(`${W} [data-configure="entries"]`).count(), 0);
			assert.deepEqual(
				await page.locator(`${W} [data-field-page]`).evaluate((p) => {
					const after = (b) => !!(p.querySelector('[data-acts]').compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);
					return [...p.querySelectorAll('[data-configure]')].map(after);
				}),
				[true, true, true]
			);
			assert.equal((await listed('data-primary')).length, 1);
			assert.equal(await page.locator(`${W} [data-primary]`).getAttribute('data-log'), 'off');
			const sizes = await page.locator(`${W} [data-acts] button.round`).evaluateAll((all) => all.map((b) => [b.classList.contains('primary'), b.getBoundingClientRect().width]));
			const big = sizes.find(([p]) => p)[1];
			assert.ok(sizes.every(([p, w]) => p || w < big) && big >= 64, `the default the largest, a thumb's: ${JSON.stringify(sizes)}`);
			assert.deepEqual(await aliases(), ['nap']);
			await open('mood');
			assert.deepEqual(await listed('data-log'), ['change']);
			assert.equal(await page.locator(`${W} [data-primary]`).getAttribute('data-log'), 'change', "a change's primary opens its list (da_b3t3m5cp)");
			await open('coffee');
			assert.deepEqual(await listed('data-log'), ['moment']);
			assert.equal(await page.locator(`${W} [data-primary]`).getAttribute('data-log'), 'moment');
			assert.equal(await page.locator(`${W} [data-log-more]`).count(), 0, 'no «moment+»');
			assert.equal(await page.locator(`${W} [data-analyze]`).count(), 1);
			assert.deepEqual(await aliases(), ['cof', 'early'], "one button per alias of coffee's, none of sleep's");
			// The tail alone, and no time section.
			assert.equal(await page.locator(`${W} [data-view], ${W} [data-more-time], ${W} [data-nudger]`).count(), 0);

			// «moment» and the alias each log one coffee.
			const coffees = async () => (JSON.parse((await app.run(['tail', 'coffee', '--json'])).stdout).rows ?? []).length;
			const before = await coffees();
			await page.locator(`${W} [data-log="moment"] button`).click();
			await until(coffees, (n) => n === before + 1);
			await page.locator(`${W} [data-alias="cof"] button`).click();
			await until(coffees, (n) => n === before + 2);

			// A row selected: the entry's commands; cleared, the log buttons again.
			const row = page.locator(`${W} tbody tr[data-hid]`).first();
			await row.click();
			await until(() => page.locator(`${W} [data-acts="entry"]`).count(), (n) => n === 1);
			assert.deepEqual(await until(() => listed('data-command'), (c) => c.includes('delete')), ['delete', 'retime', 'view', 'update']);
			await row.click();
			await until(() => listed('data-log'), (l) => l.length === 1);

			// The foot: Appearance's placement, Data's {}, Aliases' @, each opening in the widget (test below).
			assert.equal(await page.locator(`${W} [data-configure="basics"] svg[data-placement]`).count(), 1);
			assert.equal(await page.locator(`${W} [data-configure="data"] .mark`).innerText(), '{}');
			assert.equal(await page.locator(`${W} [data-configure="aliases"] .mark`).innerText(), '@');
			const front = () => page.evaluate(() => window.datum.layout.current().root.tabs[window.datum.layout.current().root.active].layout);

			// «analyze»: the field's pill, on the Analyze tab.
			const wide = await page.locator(`${W} [data-analyze]`).boundingBox();
			const whole = await page.locator(`${W} [data-field-page]`).boundingBox();
			assert.ok(Math.abs(wide.width - whole.width) < 2, `Analyze is ${wide.width} of ${whole.width}`);
			await page.locator(`${W} [data-analyze]`).click();
			await until(front, (name) => name === 'analyze');
			await until(() => page.locator('.prompt-bar .pill.field .label').innerText(), (t) => t === 'coffee');
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});

// da_pa0neew3, vividn, 2026-12-24: «put the primary action button over to the left. … show the icon of the field for
// moment … instead of "moment" written below the button write "<field> now". If a time is selected then "<field> at
// <time>" or "<field> 5m ago"», with «a nice (-5m) button for time and a (5m) button for dur».
test('the primary button: at the left, its face the symbol, its name the field and when; −5m and 5m beside it', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			for (const line of [
				'moment coffee -y -t 09:00',
				'setup coffee --symbol 🍵',
				'on sleep -y -t 22:00',
				'off sleep -y -t 23:00',
				'change mood happy -y -t 08:00',
				'record book dune'
			])
				assert.equal((await app.runLine(line)).code, 0, line);
			await app.redraw();
			const open = async (field) => {
				const back = page.locator(`${W} [data-field-page] .back`);
				if (await back.count()) await back.click();
				await page.locator(`${W} button.row[data-field="${field}"]`).click();
				await page.locator(`${W} [data-field-page="${field}"]`).waitFor();
			};
			const primary = page.locator(`${W} [data-primary] button`);
			const name = () => primary.locator('.name').innerText();
			const named = async (want) => assert.equal(await until(name, (n) => n === want).catch(name), want);
			const step = (kind) => page.locator(`${W} [data-step="${kind}"] > button`);
			const point = (at) => page.evaluate((ms) => window.datum.cursor.set(new Date(ms)), at);
			const rows = async (field) => JSON.parse((await app.run(['tail', field, '--json'])).stdout).rows;
			const last = async (field, count) => (await until(() => rows(field), (r) => r.length === count)).at(-1);

			await open('coffee');
			assert.equal(await primary.getAttribute('data-glyph'), '🍵', "the field's symbol, two UTF-16 units though it is");
			await named('coffee now');
			assert.equal(await step('dur').count(), 0, 'a moment has no length');
			const lefts = await page.locator(`${W} [data-acts] button`).evaluateAll((all) => all.map((b) => b.getBoundingClientRect().left));
			const { x } = await primary.boundingBox();
			assert.ok(lefts.every((l) => l >= x), `leftmost: ${x} of ${lefts}`);

			await point(todayAt(14, 5));
			await named('coffee at 14:05');
			await step('time').click();
			await named('coffee at 14:00');
			// A tap on the time is now again.
			await page.locator(`${W} [data-step="time"] .pill button`).last().click();
			await named('coffee now');

			// A whole day: back from its end, as the clock dragged left.
			await page.locator('.time-row [data-date-bubble]').click();
			await named('coffee full day');
			await step('time').click();
			await named('coffee at 23:55');
			await page.locator(`${W} [data-step="time"] .pill button`).last().click();
			await named('coffee now');

			await step('time').click();
			await named('coffee 5m ago');
			await step('time').click();
			await step('time').click();
			await named('coffee 15m ago');
			await primary.click();
			const cup = await last('coffee', 2);
			assert.equal(Date.parse(cup.time), HELD_AT - 15 * 60_000);
			await named('coffee now');

			await open('sleep');
			assert.equal(await primary.getAttribute('data-glyph'), '■', 'off, a press turns it on');
			await named('sleep now');
			await step('dur').click();
			await named('sleep now');
			assert.match(await page.locator(`${W} [data-step="dur"] .pill`).innerText(), /5m/);
			await primary.click();
			const nap = await last('sleep', 3);
			assert.equal(nap.dur_seconds, 300, JSON.stringify(nap));

			await open('mood');
			await named('mood now');
			assert.equal(await step('time').count(), 1);
			assert.equal(await step('dur').count(), 1);

			await open('book');
			assert.equal(await page.locator(`${W} [data-step]`).count(), 0, 'a record has no time');
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});

// da_b3t3m5cp: a change field's «change» opens its states: the defined in order, a + row, then the others seen, the
// latest first, none archived; a seen state's + defines it, the + row logs a new one and defines it, and Edit states
// renames and reorders, writing the spec.
test("a change field's list: defined, the + row, seen by recency; + defines; Edit states renames and reorders", async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			for (const line of [
				'change mood happy -y -t 08:00',
				'change mood sad -y -t 09:00',
				'change mood zen -y -t 10:00',
				'change mood calm -y -t 11:00',
				'change mood gone -y -t 12:00',
				'setup mood --states happy,sad,gone',
				'setup mood --archive-state gone'
			])
				assert.equal((await app.runLine(line)).code, 0, line);
			await app.redraw();
			await page.locator(`${W} button.row[data-field="mood"]`).click();
			await page.locator(`${W} [data-log="change"] button`).click();
			const sheet = page.locator('dialog[data-change-sheet="mood"]');
			const rows = () =>
				sheet.locator('li').evaluateAll((all) =>
					all.map((li) => (li.dataset.defined ? `d:${li.dataset.defined}` : li.dataset.seen ? `s:${li.dataset.seen}` : li.dataset.archived ? `a:${li.dataset.archived}` : 'new'))
				);
			const states = async () => JSON.parse((await app.run(['setup', 'mood', '--json'])).stdout).allowed_states;
			await until(rows, (r) => r.length === 5);
			assert.deepEqual(await rows(), ['d:happy', 'd:sad', 'new', 's:calm', 's:zen']);

			// A seen state's +: the last of the defined.
			await sheet.locator('[data-seen="zen"] .plus').click();
			await until(states, (s) => s?.join() === 'happy,sad,zen');
			await until(rows, (r) => r.join() === 'd:happy,d:sad,d:zen,new,s:calm');

			// The + row: the change logged, the state defined, the list closed.
			await sheet.locator('[data-new] input').fill('bored');
			await sheet.locator('[data-new] input').press('Enter');
			await until(() => sheet.count(), (n) => n === 0);
			await until(states, (s) => s?.join() === 'happy,sad,zen,bored');
			const last = async () => JSON.parse((await app.run(['tail', 'mood', '--json'])).stdout).rows.at(-1).state;
			assert.equal(await until(last, (s) => s === 'bored'), 'bored');

			// Edit states: the archived listed, unticked; a rename, and a move up, each written.
			await page.locator(`${W} [data-log="change"] button`).click();
			await sheet.locator('.edit').click();
			await until(rows, (r) => r.join() === 'd:happy,d:sad,d:zen,d:bored,new,s:calm,a:gone');
			await sheet.locator('[data-defined="sad"] input.name').fill('blue');
			await sheet.locator('[data-defined="sad"] input.name').press('Enter');
			await until(states, (s) => s?.join() === 'happy,blue,zen,bored');
			await until(rows, (r) => r.includes('d:blue'));
			await sheet.locator('[data-defined="bored"] .handle').focus();
			await page.keyboard.press('ArrowUp');
			await until(states, (s) => s?.join() === 'happy,blue,bored,zen');

			// The order kept: the list opened again draws it.
			await sheet.locator('.close').first().click();
			await until(() => sheet.count(), (n) => n === 0);
			await page.locator(`${W} [data-log="change"] button`).click();
			await until(rows, (r) => r.join() === 'd:happy,d:blue,d:bored,d:zen,new,s:calm');

			// A tap on a state changes the field to it.
			await sheet.locator('[data-defined="zen"] .pick').click();
			await until(last, (s) => s === 'zen');
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});

// da_pdggtk45, vividn, 2026-12-19: «put each of the sections inside of the fields widget», «it should just be embedded
// inside the fields widget», «remove the > on the basics/appearance/etc buttons». Each of the square, Appearance, Data
// and Aliases takes the page's place inside the widget's box, the header and the root tabs still uncovered, a back
// returning to the page; an edit in one writes one `setup F` naming it (da_xf1obsvv).
test("a field's sections open inside the fields widget, no chevron, and an edit in each is saved", async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			assert.equal((await app.runLine('moment coffee -y -t 09:00')).code, 0);
			await app.redraw();
			await page.locator(`${W} button.row[data-field="coffee"]`).click();
			const fieldPage = page.locator(`${W} [data-field-page="coffee"]`);
			await fieldPage.waitFor();
			const specOf = async () => JSON.parse((await app.run(['setup', 'coffee', '--json'])).stdout);

			// `show`, not `open`: no `›` drawn after the square or a foot button.
			const marks = await page.locator(`${W} [data-square], ${W} [data-configure]`).evaluateAll((all) =>
				all.map((b) => [b.dataset.act, getComputedStyle(b, '::after').content])
			);
			assert.equal(marks.length, 4);
			for (const [kind, after] of marks) {
				assert.equal(kind, 'show');
				assert.ok(after === 'none' || after === 'normal', `no chevron: ${after}`);
			}

			/** Open `which` (the square or a foot button), the view it shows inside the widget, the bars uncovered. */
			const opened = async (button, view) => {
				await page.locator(`${W} ${button}`).click();
				const shown = page.locator(`${W} [data-field-page="coffee"] ${view}`);
				await shown.waitFor();
				const [w, v] = [await page.locator(`${W} > section`).boundingBox(), await shown.boundingBox()];
				assert.ok(v.x >= w.x - 1 && v.y >= w.y - 1 && v.x + v.width <= w.x + w.width + 1, `${view} inside the widget`);
				assert.equal(await page.locator('dialog[open]').count(), 0, 'no modal');
				for (const bar of ['header.top-bar', 'nav.root-bar'])
					assert.ok(
						await page.locator(bar).evaluate((el) => {
							const r = el.getBoundingClientRect();
							return el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
						}),
						`${bar} uncovered`
					);
				assert.equal(await page.locator(`${W} [data-acts]`).count(), 0, "the page's place");
			};
			const back = async () => {
				await page.locator(`${W} [data-back-to-page]`).click();
				await page.locator(`${W} [data-field-page="coffee"] [data-acts]`).waitFor();
			};
			const seen = await app.spyOnRunner();
			const setups = async () => (await seen()).filter((argv) => argv[0] === 'setup' && argv.length > 2 && argv[2] !== '--json').map((argv) => argv.join(' '));

			// Basics: one button per kind, each saying what it is.
			await opened('[data-square]', '[data-basics="coffee"]');
			const kinds = page.locator(`${W} [data-basics] [role="radiogroup"] [data-verb]`);
			assert.equal(await kinds.count(), 5);
			for (const line of await kinds.locator('.line').allInnerTexts()) assert.ok(line.length > 5, line);
			await page.locator(`${W} [data-basics] input.description`).fill('a cup');
			await back();
			await until(specOf, (s) => s.description === 'a cup');

			// Appearance: color, symbol and the placement editor; no description, which is Basics' (vividn, 2026-12-19).
			await opened('[data-configure="basics"]', '[data-section="basics"] .placement');
			assert.equal(await page.locator(`${W} [data-section="basics"] input.description`).count(), 0);
			await page.locator(`${W} [data-section] button[aria-label^="the field's color:"]`).click();
			const swatches = page.locator(`dialog.sheet [aria-label="the field's color, choose"]`);
			await swatches.locator('[role="option"]').nth(2).click();
			await swatches.waitFor({ state: 'detached' });
			const color = await page.locator(`${W} [data-section] button[aria-label^="the field's color:"]`).getAttribute('data-color');
			await back();
			await until(specOf, (s) => s.color === color && s.description === 'a cup');

			// Data: a key.
			await opened('[data-configure="data"]', '[data-section="data"] button.add');
			await page.locator(`${W} [data-section] button.add`).click();
			await page.locator(`${W} [data-section] li.key input.name`).last().fill('cups');
			await back();
			await until(specOf, (s) => JSON.stringify(s).includes('"cups"'));

			// Aliases: the words made from it, switched off.
			await opened('[data-configure="aliases"]', '[data-section="aliases"] input.autoalias');
			await page.locator(`${W} [data-section] input.autoalias`).uncheck();
			await back();
			await until(specOf, (s) => s.no_autoalias === true);
			await app.idle();
			assert.deepEqual(await setups(), ['setup coffee --description a cup', `setup coffee --color ${color}`, 'setup coffee --data-key cups', 'setup coffee --no-autoalias']);
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});
