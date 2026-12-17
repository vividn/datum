// A field's own page (da_27n2qu6u), laid out by da_8g2p3r0q: the tail alone, no time section; under it the
// field's log buttons, its kind's word and «+» (Collect on the field, its time section open), «analyze», and one
// button per alias of the person's that logs to it; with a tail row selected, the entry's commands instead; at
// the foot Appearance, Data and Aliases, each opening setup at its tab. The default log button is the primary one (da_aehsgw3w).

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { fieldNamed, leaveField } from './support/field.mjs';
import { PHONE, settled } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const W = '.host[data-widget="fieldlist"]';

test("a field's page: the tail, its log, alias and entry buttons, «moment+», and the three foot buttons", async () => {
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
			assert.deepEqual(await listed('data-log'), ['on', 'off']);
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
			const sizes = await page.locator(`${W} [data-acts] button`).evaluateAll((all) => all.map((b) => [b.classList.contains('primary'), b.getBoundingClientRect().width]));
			const big = sizes.find(([p]) => p)[1];
			assert.ok(sizes.every(([p, w]) => p || w < big) && big >= 64, `the default the largest, a thumb's: ${JSON.stringify(sizes)}`);
			assert.deepEqual(await aliases(), ['nap']);
			await open('mood');
			assert.deepEqual(await listed('data-log'), ['change']);
			assert.equal(await page.locator(`${W} [data-primary]`).getAttribute('data-log'), 'change', "a change's primary opens its list (da_b3t3m5cp)");
			await open('coffee');
			assert.deepEqual(await listed('data-log'), ['moment']);
			assert.equal(await page.locator(`${W} [data-primary]`).getAttribute('data-log'), 'moment');
			assert.equal(await page.locator(`${W} [data-log-more] .name`).innerText(), 'moment+');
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

			// «moment+»: a sheet holding Collect on coffee alone, its time section open.
			await page.locator(`${W} [data-log-more] button`).click();
			const sheet = page.locator('dialog[data-log-sheet="coffee"]');
			await sheet.locator('[data-when]').first().waitFor();
			await sheet.locator('[data-when-more], [data-earlier]').first().waitFor();
			await sheet.locator('.close').first().click();
			await until(() => sheet.count(), (n) => n === 0);

			// A row selected: the entry's commands; cleared, the log buttons again.
			const row = page.locator(`${W} tbody tr[data-hid]`).first();
			await row.click();
			await until(() => page.locator(`${W} [data-acts="entry"]`).count(), (n) => n === 1);
			assert.deepEqual(await until(() => listed('data-command'), (c) => c.includes('delete')), ['retime', 'retime-to', 'delete', 'view', 'edit']);
			await row.click();
			await until(() => listed('data-log'), (l) => l.length === 1);

			// The foot: Appearance's placement, Data's {}, Aliases' @; Aliases opens setup on its tab.
			assert.equal(await page.locator(`${W} [data-configure="basics"] svg[data-placement]`).count(), 1);
			assert.equal(await page.locator(`${W} [data-configure="data"] .mark`).innerText(), '{}');
			assert.equal(await page.locator(`${W} [data-configure="aliases"] .mark`).innerText(), '@');
			const front = () => page.evaluate(() => window.datum.layout.current().root.tabs[window.datum.layout.current().root.active].layout);
			for (const tab of ['aliases', 'data']) {
				await page.locator(`${W} [data-configure="${tab}"]`).click();
				await until(() => fieldNamed(page), (f) => f === 'coffee');
				await page.locator(`.host.setup [data-tab="${tab}"][aria-selected="true"]`).waitFor();
				await settled(page);
				await leaveField(page);
				await until(front, (name) => name === 'fieldlist');
				await page.locator(`${W} [data-field-page="coffee"]`).waitFor();
			}

			// «analyze»: the field's pill, on the Analyze tab.
			await page.locator(`${W} [data-analyze] button`).click();
			await until(front, (name) => name === 'analyze');
			await until(() => page.locator('.prompt-bar .pill.field .label').innerText(), (t) => t === 'coffee');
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
