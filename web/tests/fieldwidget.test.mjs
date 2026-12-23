// A field's sections and Basics in the fields widget, once it is made (da_pdggtk45, da_b6sqpx7k): its states' rows, the
// placement's samples, its keys; the foot of its Basics, which says TRACKED, IGNORED or FINISHED and walks its setup's
// saved history; its rename. Each edit is written as its section is left. How a field is made is newfield.test.mjs's,
// what each edit writes track.test.mjs's, the widget's coming and going specplace.test.mjs's.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import { VERBS } from '../src/lib/track.ts';
import { DESKTOP, PHONE } from './support/layout.mjs';
import { BASICS, FIELD_FORM, W, chooseKind, nameField, openField, saveField, specOf } from './support/field.mjs';
import { defaultColor } from '../src/lib/fields.ts';
import { until } from './support/until.mjs';
import { reach as reachCommand } from './support/commands.mjs';

before(startApp);
after(stopApp);

/** `#rrggbb` as the browser computes it. */
const rgb = (hex) => `rgb(${[1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(', ')})`;
/** Whether a text box has the focus: on a phone, the keyboard up. */
const typing = (page) => page.evaluate(() => !!document.activeElement?.matches('input, textarea, [contenteditable]'));

/** A widget of `kind` in the page's first pane, as the chooser puts one. */
const put = async (page, kind) => {
	const tab = await page.evaluate(() => window.datum.layout.current().root.tabs[0].content.children[0].tabs[0].id);
	await page.evaluate(([tab, kind]) => window.datum.shell.widgetInto(tab, kind), [tab, kind]);
	return page.locator(`section.pane[data-title="${kind === 'fieldlist' ? 'fields' : kind}"]`);
};

describe('a field\'s sections', () => {
	const shared = sharedApp(DESKTOP);

	// The key a line's leftover words go to is a row's mode (da-zqnt3).
	test('the rest-of-line row of a saved field is read, renamed, made one string and removed, each in its one `setup F`', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await app.run(['track', 'emotion', '--verb', 'occur', '-R', 'emotions']);
			const route = async () => {
				const { remainder, string_remainder } = JSON.parse((await app.run(['setup', 'emotion', '--json'])).stdout);
				return [remainder, string_remainder];
			};
			const row = page.locator(`${FIELD_FORM} ul.data li.key[data-mode^="R"], ${FIELD_FORM} ul.data li.key[data-mode="SR"]`);
			for (const [change, stored] of [
				[() => row.locator('input.name').fill('words'), ['words', undefined]],
				[() => row.locator('.mode').click(), ['words', true]],
				[() => row.locator('.remove').click(), [undefined, undefined]]
			]) {
				await openField(page, 'emotion', 'data');
				assert.equal(await row.locator('input.name').inputValue(), (await route())[0]);
				await change();
				assert.equal((await saveField(page)).code, 0);
				assert.deepEqual(await route(), stored);
			}
		});
	});

	// da-i9upr, vividn, 2026-10-19: «move the placement to the basics tab and show what the data looks like
	// displayed … for card, embed the data widget directly on the basics».
	// da-srrqd, vividn, 2026-10-22: the samples «should actually be inside the placement configuration tool».
	test('Appearance draws each kind as it is logged in its lane on the band; a change\'s states start at off; a record\'s keys are there', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			for (const { verb } of VERBS) await app.run(['track', `a_${verb}`, '--verb', verb]);
			await app.redraw();
			const at = (sel) => page.locator(`${FIELD_FORM} [data-panel="basics"] ${sel}`);
			/** Wait for the band to draw `field`'s sample as `ok` says: its blocks' states, and how many dots. */
			const drawn = (field, what, ok) => {
				const own = at(`.placement .band g.field[data-field="${field}"]`);
				return until(
					async () => ({
						blocks: await own.locator('rect.block').evaluateAll((all) => all.map((b) => b.dataset.state)),
						dots: await own.locator('.point-fg').count()
					}),
					ok
				).catch((e) => assert.fail(`never drawn: ${what}: ${e.message}`));
			};

			await openField(page, 'a_occur', 'basics');
			await drawn('a_occur', 'the dots of a moment', ({ blocks, dots }) => dots === 8 && blocks.length === 0);
			assert.equal(await at('.placement .box').count(), 0, 'no box at rest (da-r6wwe)');
			await openField(page, 'a_start', 'basics');
			await drawn('a_start', 'on with off between', ({ blocks, dots }) => dots === 0 && blocks.length === 4 && blocks.every((s) => s === 'on'));

			// A change starts with off alone, which cannot go until there is another state.
			await openField(page, 'a_switch', 'basics');
			const off = at('.states li.off input.offer');
			assert.deepEqual([await off.isChecked(), await off.isDisabled()], [true, true]);
			await at('.states + button.add').click();
			await at('.state input.name').fill('calm');
			await drawn('a_switch', 'calm with off between', ({ blocks }) => blocks.length === 4 && blocks.every((s) => s === 'calm'));
			assert.equal(await off.isDisabled(), false);
			await off.click();
			await drawn('a_switch', 'calm with no off: one stretch', ({ blocks }) => blocks.length === 1 && blocks[0] === 'calm');
			// Off disabled is `never_false`.
			assert.equal((await saveField(page)).code, 0);
			const shown = await specOf(app, 'a_switch');
			assert.deepEqual([shown.allowed_states, shown.never_false], [['calm'], true]);

			// A record has no time: no placement, so no sample, and its keys, typed, are here.
			await openField(page, 'a_add', 'basics');
			for (const gone of ['.placement', '.states']) assert.equal(await at(gone).count(), 0, gone);
			await at('ul.data + button.add').click();
			assert.equal(await at('ul.data li.key select.type').count(), 1, 'not the Data section\'s rows');
			assert.deepEqual(app.errors, []);
		});
	});

	// da-puzij, vividn, 2026-10-22: «the individual states for switch data don't need individual symbols, just color is
	// sufficient. also, just put a ... button to the left of x button … remove the up and down arrows, and put reorg handles
	// like there are on the data tab … have the "off" state at the top look the same as the rest of the states».
	for (const [name, size] of [['a desktop', DESKTOP], ['a phone', PHONE]])
		test(`on ${name}, a switch's states are handle · color · name · … · ✕, off and on are a checkbox · color · name, and a save keeps all of it`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				await app.run(['track', 'mood', '--verb', 'switch', '--states', 'a,b,c', '--state-description', 'a=first']);
				await openField(page, 'mood', 'basics');
				const rows = page.locator(`${FIELD_FORM} .states li.state`);
				const names = () => rows.locator('.name').evaluateAll((all) => all.map((n) => n.value ?? n.textContent.trim()));
				const off = page.locator(`${FIELD_FORM} .states li.off`);
				const strike = off.locator('input.offer');
				// da-ksx39, vividn, 2026-11-11: «remove the "x" button on off, and instead have it be a checkbox to the left /
				// add a second row, also with checkbox for "on", color should be the field's».
				const onRow = page.locator(`${FIELD_FORM} .states li.on`);
				const onBox = onRow.locator('input.offer');
				/** The parts of a row, left to right, each its class and the middle of its box. */
				const parts = (row) =>
					row.evaluate((li) =>
						[...li.children].filter((c) => c.getBoundingClientRect().width).map((c) => {
							const r = c.getBoundingClientRect();
							return { part: c.className.split(' ')[0], x: r.left, y: r.top + r.height / 2 };
						})
					);

				// One line each, in order: no symbol in the row, no description under it.
				const row = await parts(rows.first());
				assert.deepEqual(row.map((p) => p.part), ['handle', 'swatch', 'name', 'remove', 'remove']);
				assert.ok(row.every((p) => p.x >= row[0].x && Math.abs(p.y - row[0].y) <= 2), JSON.stringify(row));
				assert.deepEqual(await rows.first().locator(':scope > button:not(.handle)').evaluateAll((all) => all.map((b) => b.textContent.trim())), ['', '…', '✕']);
				for (const gone of ['.tile', 'input.meaning']) assert.equal(await rows.locator(gone).count(), 0, gone);
				// Off, then on: a checkbox where the handle stands, the swatch under the states', and the word, which is
				// text and no box to type in («so that they don't look like editable text fields»); no … and no ✕.
				for (const [li, word] of [[off, 'off'], [onRow, 'on']]) {
					const line = await parts(li);
					assert.deepEqual(line.map((p) => p.part), ['offer', 'swatch', 'name'], word);
					const handle = await rows.first().locator('.handle').boundingBox();
					assert.ok(line[0].x >= handle.x && line[0].x < handle.x + handle.width, `${word}'s checkbox is not in the handle's column`);
					assert.equal(line[1].x, row[1].x, `${word}'s swatch`);
					assert.ok(line.every((p) => Math.abs(p.y - line[0].y) <= 2), `${word} is not one line: ${JSON.stringify(line)}`);
					assert.equal((await li.locator('.name').innerText()).trim(), word);
					assert.equal(await li.locator('input:not([type="checkbox"]), [contenteditable]').count(), 0, `${word} can be typed in`);
					assert.equal(await li.locator('button').count(), 0, `${word} has a button`);
				}
				assert.equal(await off.locator('.swatch').evaluate((s) => getComputedStyle(s).backgroundColor), 'rgba(0, 0, 0, 0)');
				assert.equal(await onRow.locator('.swatch').evaluate((s) => getComputedStyle(s).backgroundColor), rgb(defaultColor('mood')), 'on is not in the field\'s color');
				// Off offered, on not, as the spec says.
				assert.deepEqual([await strike.isChecked(), await onBox.isChecked()], [true, false]);

				// … opens the description and, under «advanced», the symbol; pressed again, it shuts.
				const more = page.locator(`${FIELD_FORM} [aria-label="the options of a"]`);
				await more.click();
				assert.equal(await more.getAttribute('aria-expanded'), 'true');
				assert.equal(await rows.first().locator('input.meaning').inputValue(), 'first');
				assert.equal((await rows.first().locator('.advanced').innerText()).trim().toLowerCase(), 'advanced');
				assert.equal(await rows.first().locator('.tile[aria-label^="the symbol of a:"]').count(), 1);
				await rows.first().locator('input.meaning').fill('the first');
				await more.click();
				assert.equal(await rows.locator('input.meaning').count(), 0);
				await rows.nth(1).locator('.swatch[aria-expanded]').click();
				const color = await page.locator(`${FIELD_FORM} .state .set .swatch`).nth(3).getAttribute('data-color');
				await page.locator(`${FIELD_FORM} .state .set .swatch`).nth(3).click();

				// A drag on c's handle to a's row puts c first; the arrow keys move it back down one, keeping the focus.
				const handle = (s) => page.locator(`${FIELD_FORM} [aria-label="move ${s}: drag, or the arrow keys"]`);
				// In view first: a phone's form is shorter with the bar's output open
				// (da-mwp4m), and a drag off the visible box lands on nothing.
				await handle('c').scrollIntoViewIfNeeded();
				const [from, to] = [await handle('c').boundingBox(), await rows.first().boundingBox()];
				await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
				await page.mouse.down();
				await page.mouse.move(from.x + from.width / 2, to.y + 2, { steps: 5 });
				await page.mouse.up();
				assert.deepEqual(await names(), ['c', 'a', 'b']);
				await handle('c').focus();
				await page.keyboard.press('ArrowDown');
				assert.deepEqual(await names(), ['a', 'c', 'b']);
				assert.equal(await handle('c').evaluate((el) => el === document.activeElement), true, 'the moved handle lost the focus');

				// da-yybfo, vividn, 2026-11-13: «the check boxes look out of style with the rest of the app»: drawn by the
				// app, on the form's raised ground. And «Don't cross out the whole line for off, just the color box and the
				// word off, similarly cross out on when it is not enabled»: a row not offered strikes its swatch and name,
				// never its checkbox, and draws no line across the row.
				const raised = await page.evaluate(() => {
					const probe = document.body.appendChild(document.createElement('i'));
					probe.style.background = 'var(--raised)';
					const ground = getComputedStyle(probe).backgroundColor;
					probe.remove();
					return ground;
				});
				const boxes = page.locator(`${FIELD_FORM} input.offer`);
				for (const box of await boxes.all())
					assert.deepEqual(
						await box.evaluate((b) => [getComputedStyle(b).appearance, b.checked || getComputedStyle(b).backgroundColor]),
						['none', (await box.isChecked()) || raised]
					);
				/** Whether each of a row's name, swatch and checkbox is struck, and whether a line crosses the row. */
				const struck = (li) =>
					li.evaluate((row) => {
						const css = (sel, pseudo) => getComputedStyle(row.querySelector(sel), pseudo);
						const across = (el) => [getComputedStyle(el).backgroundImage, getComputedStyle(el, '::after').content].some((v) => v !== 'none');
						return {
							name: css('.name').textDecorationLine.includes('line-through'),
							swatch: css('.swatch').backgroundImage !== 'none',
							box: css('input').textDecorationLine.includes('line-through') || across(row.querySelector('input')),
							row: across(row)
						};
					});
				const clear = { name: false, swatch: false, box: false, row: false };
				assert.deepEqual([await strike.isChecked(), await struck(off)], [true, clear]);
				assert.deepEqual([await onBox.isChecked(), await struck(onRow)], [false, { ...clear, name: true, swatch: true }]);
				await strike.click();
				assert.deepEqual([await strike.isChecked(), await struck(off)], [false, { ...clear, name: true, swatch: true }]);
				await strike.click();
				assert.equal(await strike.isChecked(), true);
				await strike.click();
				// On checked lists `true`, first, and is struck no more.
				await onBox.click();
				assert.deepEqual([await onBox.isChecked(), await struck(onRow)], [true, clear]);

				assert.equal((await saveField(page)).code, 0);
				const shown = JSON.parse((await app.run(['setup', 'mood', '--json'])).stdout);
				assert.deepEqual(shown.allowed_states, ['true', 'a', 'c', 'b']);
				assert.deepEqual(shown.state_colors, { b: color });
				assert.deepEqual(shown.state_descriptions, { a: 'the first' });
				assert.equal(shown.never_false, true);
				// `true` is the CLI's on: logged, it stores `true` and reads «on».
				await app.run(['change', 'mood', 'true', '-y', '-t', '10:00']);
				const [entry] = JSON.parse((await app.run(['tail', 'mood', '--json'])).stdout).rows;
				assert.deepEqual([entry.state, entry.state_label], [true, 'on']);

				// Opened again, on is checked and in no state row; unchecked, the save lists no `true`.
				await openField(page, 'mood', 'basics');
				assert.deepEqual([await strike.isChecked(), await onBox.isChecked()], [false, true]);
				assert.deepEqual(await names(), ['a', 'c', 'b']);
				await onBox.click();
				assert.equal((await saveField(page)).code, 0);
				assert.deepEqual(JSON.parse((await app.run(['setup', 'mood', '--json'])).stdout).allowed_states, ['a', 'c', 'b']);

				// It cannot take off away while `false` is a state, nor while there is no other; on is another.
				await openField(page, 'mood', 'basics');
				await strike.click();
				await page.locator(`${FIELD_FORM} .states + button.add`).click();
				await rows.last().locator('input.name').fill('false');
				assert.deepEqual([await strike.isChecked(), await strike.isDisabled()], [true, true]);
				assert.match(await strike.getAttribute('title'), /\bfalse\b/, 'the title names the state in the way');
				await onBox.click();
				for (const s of ['false', 'a', 'c', 'b']) await page.locator(`${FIELD_FORM} [aria-label="remove ${s}"]`).click();
				assert.equal(await strike.isDisabled(), false, 'on is another state');
				await onBox.click();
				assert.equal(await strike.isDisabled(), true);
				assert.match(await strike.getAttribute('title'), /another state/, 'a disabled checkbox says why');
				assert.deepEqual(app.errors, []);
			}, size);
		});

	// da-ua9gv: a state dragged past a taller one (its … open) swapped with it on every move, the taller row's bottom
	// edge below the pointer again after each swap. It passes a neighbor once the pointer reaches the neighbor's middle.
	for (const [name, size, finger] of [['a mouse on a desktop', DESKTOP, false], ['a finger on a phone', PHONE, true]])
		test(`with ${name}, a state dragged past a taller one moves once and lands under the pointer`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				await app.run(['track', 'mood', '--verb', 'switch', '--states', 'a,b,c']);
				await openField(page, 'mood', 'basics');
				const rows = page.locator(`${FIELD_FORM} .states li.state`);
				const names = () => rows.locator('.name').evaluateAll((all) => all.map((n) => n.textContent.trim()).join(''));
				await page.locator(`${FIELD_FORM} [aria-label="the options of b"]`).click();
				const grip = await page.locator(`${FIELD_FORM} [aria-label="move a: drag, or the arrow keys"]`).boundingBox();
				const [a, b] = [await rows.nth(0).boundingBox(), await rows.nth(1).boundingBox()];
				assert.ok(b.height > 2 * a.height, `b's … makes it the taller: ${a.height} and ${b.height}`);

				// From a's handle down to near b's bottom, the order read after every move.
				const [x, y] = [grip.x + grip.width / 2, grip.y + grip.height / 2];
				const end = b.y + b.height - 4;
				const cdp = finger && (await page.context().newCDPSession(page));
				const touch = (type, at) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: at === undefined ? [] : [{ x, y: at }] });
				const seen = [await names()];
				if (finger) await touch('touchStart', y);
				else {
					await page.mouse.move(x, y);
					await page.mouse.down();
				}
				for (let i = 1; i <= 30; i++) {
					const at = y + ((end - y) * i) / 30;
					await (finger ? touch('touchMove', at) : page.mouse.move(x, at));
					seen.push(await names());
				}
				await (finger ? touch('touchEnd') : page.mouse.up());
				if (cdp) await cdp.detach();

				assert.deepEqual(seen.filter((s, i) => s !== seen[i - 1]), ['abc', 'bac'], seen.join(' '));
				const landed = await rows.nth(1).boundingBox();
				assert.ok(landed.y <= end && end <= landed.y + landed.height, `a's row ${JSON.stringify(landed)} is under ${end}`);
				assert.deepEqual(app.errors, []);
			}, size);
		});

	// da-sbgff, vividn, 2026-11-13: «disable direct text editing for other states as well, preferring to use a rename
	// button inside of the ..., which then renames that state everywhere», and «Put options for archiving state inside
	// the ... section in addition to the rename».
	test('a saved state\'s name is a word: its … renames it everywhere after a dry run, and archives it, which Bring back undoes', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await app.run(['track', 'mood', '--verb', 'switch', '--states', 'good,meh']);
			await app.run(['switch', 'mood', 'meh', '-y', '-t', '10:00']);
			// Known only by what it carries, never listed: archived to the CLI, so to the form (da-asr9x).
			await app.run(['setup', 'mood', '--state-description', 'old=was']);
			const spec = async () => JSON.parse((await app.run(['setup', 'mood', '--json'])).stdout);
			await openField(page, 'mood', 'basics');
			const rows = page.locator(`${FIELD_FORM} .states li.state`);
			const names = () => rows.locator('.name').evaluateAll((all) => all.map((n) => n.value ?? n.textContent.trim()));
			await until(names, (n) => n.join() === 'good,meh');
			assert.equal(await rows.locator('input.name').count(), 0, 'a saved state\'s name can be typed in');
			// One added is typed until it is saved: the rename saves it first, as leaving does, so it is kept.
			await page.locator(`${FIELD_FORM} .states + button.add`).click();
			await rows.last().locator('input.name').fill('bad');

			await page.locator(`${FIELD_FORM} [aria-label="the options of meh"]`).click();
			const to = page.locator(`${FIELD_FORM} input[aria-label="rename meh to"]`);
			assert.equal(await to.inputValue(), 'meh');
			const rename = page.locator(`${FIELD_FORM} .options button.at-once`, { hasText: 'rename' });
			assert.equal(await rename.isDisabled(), true, 'an unchanged name renames nothing');
			await to.fill('okay');
			await rename.click();
			const told = page.locator(`${FIELD_FORM} .options .told`);
			assert.match(await told.innerText(), /would rename mood:meh → mood:okay: 1 entry/);
			assert.deepEqual((await spec()).allowed_states, ['good', 'meh'], 'the dry run wrote');
			assert.equal((await rename.innerText()).trim(), 'confirm rename');
			await rename.click();
			await until(names, (n) => n.join() === 'good,okay,bad');
			assert.deepEqual((await spec()).allowed_states, ['good', 'okay', 'bad']);
			const [entry] = JSON.parse((await app.run(['tail', 'mood', '--json'])).stdout).rows;
			assert.equal(entry.state, 'okay');

			// A refusal is said as the CLI says it.
			await page.locator(`${FIELD_FORM} [aria-label="the options of good"]`).click();
			await page.locator(`${FIELD_FORM} input[aria-label="rename good to"]`).fill('okay');
			await rename.click();
			await until(() => page.locator(`${FIELD_FORM} .told.refused`).innerText(), (t) => /already a state of `mood`/.test(t));

			// Archived, it leaves the list for the group under it; Bring back lists it again.
			const gone = page.locator(`${FIELD_FORM} ul.archived li.gone .name`);
			await page.locator(`${FIELD_FORM} .options button.at-once`, { hasText: 'archive' }).click();
			await until(names, (n) => n.join() === 'okay,bad');
			assert.deepEqual(await gone.allInnerTexts(), ['good', 'old']);
			assert.deepEqual((await spec()).archived, ['good']);
			await page.locator(`${FIELD_FORM} ul.archived [aria-label="the options of good"]`).click();
			await page.locator(`${FIELD_FORM} ul.archived button.at-once`, { hasText: 'bring back' }).click();
			await until(names, (n) => n.join() === 'okay,bad,good');
			assert.deepEqual(await gone.allInnerTexts(), ['old']);
			assert.equal((await spec()).archived, undefined);
			assert.deepEqual(app.errors, []);
		});
	});

});

describe('the fields widget', () => {
	const shared = sharedApp(DESKTOP);

	// `setup`, in the fields submenu (da-fg4w4): `track` writes its word on the line now, as any command does.
	test('`setup` in the commands widget opens the presets and manual setup, and writes no line', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			const setup = await reachCommand((await put(page, 'command')).locator('.bar.commands'), 'setup');
			assert.equal(await setup.getAttribute('data-act'), 'open');
			await setup.click();
			await page.locator(`${W} form.manual`).waitFor();
			assert.equal(await page.locator('.prompt-bar input').first().inputValue(), '', 'the tap wrote a line as well');
		});
	});

	// In a pane it is where someone chose to work (da_zv4oi7r4): a new field is made there, not in a place of its own.
	test('in a pane, it takes a new field, whose page opens there', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			const pane = await put(page, 'fieldlist');
			await pane.locator('button.track').waitFor();
			await page.evaluate(() => void window.datum.field());
			await pane.locator('form.manual').waitFor();
			await nameField(page, 'nap');
			await chooseKind(page, 'start');
			await pane.locator('[data-field-page="nap"]').waitFor();
			assert.equal((await specOf(app, 'nap')).verb, 'start');
			assert.equal(await page.locator('dialog[open]').count(), 0, 'a widget in view opened a place as well');
			assert.deepEqual(app.errors, []);
		});
	});

	// vividn, 2026-10-31: «on the web, it should fail once warning that the other field name already exists and then give you the option to merge the other name into it» (da-icna7).
	test('«rename» onto a name that exists warns, offers the merge with its numbers, and only a yes merges', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await app.run(['occur', 'coffe', '-t', '2026-03-01T08:00:00Z']);
			await app.run(['occur', 'coffe', '-t', '2026-03-01T10:00:00Z', 'cups=1']);
			await app.run(['occur', 'coffee', '-t', '2026-03-01T10:00:00Z', 'cups=2']);
			const fields = async () => (await app.entries()).map((e) => e.field).sort();
			const offer = async () => {
				await page.locator(`${BASICS} button.rename`).click();
				const ask = page.locator('dialog.ask');
				await ask.locator('input').fill('coffee');
				await ask.locator('button[value]').click();
				const confirm = page.locator('dialog.confirm');
				await confirm.waitFor();
				return confirm;
			};
			await openField(page, 'coffe', 'square');
			const before = await fields();

			const declined = await offer();
			const said = await declined.locator('p').innerText();
			for (const fact of [/\bcoffee\b/, /\b2\b/, /data\.cups/]) assert.match(said, fact);
			await page.keyboard.press('Escape');
			await declined.waitFor({ state: 'detached' });
			assert.deepEqual(await fields(), before);
			assert.equal(await page.locator(`${BASICS} [data-name]`).innerText(), 'coffe');

			await (await offer()).locator('button[value="merge"]').click();
			await page.locator(`${W} [data-field-page="coffee"]`).waitFor();
			assert.deepEqual(await fields(), ['coffee', 'coffee']);
			assert.equal(JSON.parse((await app.run(['conflicts', 'list', '--show', 'json'])).stdout).length, 1);
			assert.deepEqual(app.errors, []);
		});
	});

	// vividn, 2026-10-19: «there should probably be an explicit rename button though» (da-qimwi).
	test('«rename» on a field asks the new name, shows the dry run, runs `rename`, and the panes show the new name', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await app.run(['track', 'mood', '--verb', 'switch', '--add-state', 'good']);
			await app.run(['track', 'tea', '--verb', 'occur']);
			await app.run(['switch', 'mood', 'good']);
			await app.clock.forward(60_000);
			await app.run(['switch', 'mood', 'bad']);
			await app.redraw();
			const tail = page.locator('section.pane[data-title="tail"] tbody');
			await until(() => tail.innerText(), (t) => t.includes('mood'));
			// No rename on a new field: nothing to rename yet.
			await openField(page);
			await nameField(page, 'thing');
			assert.equal(await page.locator(`${BASICS} button.rename`).count(), 0);
			await openField(page, 'mood', 'square');
			const button = page.locator(`${BASICS} button.rename`);
			assert.equal((await button.innerText()).trim(), 'rename');
			const [box, name] = [await button.boundingBox(), await page.locator(`${BASICS} [data-name]`).boundingBox()];
			assert.ok(box.x > name.x && box.y < name.y + name.height && name.y < box.y + box.height, 'rename is not beside the name');

			// A name that cannot be is refused by the dry run, and asked again saying why.
			const ask = page.locator('dialog.ask');
			await button.click();
			assert.equal(await ask.locator('input').inputValue(), 'mood');
			await ask.locator('input').fill('spec');
			await ask.locator('button[value]').click();
			await until(() => ask.locator('span').innerText(), (t) => t.includes('spec') && t.endsWith('rename mood to:') && t !== 'rename mood to:');
			assert.equal(await ask.locator('input').inputValue(), 'spec');
			await ask.locator('input').fill('feeling');
			await ask.locator('button[value]').click();
			// The dry run's counts — the two switches — and nothing moved yet.
			const confirm = page.locator('dialog.confirm');
			await confirm.waitFor();
			const counted = await confirm.locator('p').innerText();
			for (const fact of [/\bmood\b/, /\bfeeling\b/, /\b2\b/]) assert.match(counted, fact);
			assert.equal((await app.entries()).filter((e) => e.field === 'mood').length, 2);
			await confirm.locator('button[value="rename"]').click();

			// The page is on the new name, and the panes show it with its entries.
			await page.locator(`${W} [data-field-page="feeling"]`).waitFor();
			assert.deepEqual((await app.entries()).map((e) => e.field).sort(), ['feeling', 'feeling']);
			await until(() => tail.innerText(), (t) => t.includes('feeling') && !t.includes('mood'));
			// The bar's pill follows the rename (da-upig4), so collect is on the field's own view.
			await page.locator('[data-open-field="feeling"]').waitFor();
			assert.equal(await page.locator('.bar button[data-field="mood"], [data-open-field="mood"]').count(), 0);
			// One undo takes it all back.
			assert.equal((await app.run(['undo'])).code, 0);
			assert.deepEqual((await app.entries()).map((e) => e.field), ['mood', 'mood']);
			assert.deepEqual(app.errors, []);
		});
	});

	// vividn, 2026-10-19: «after selecting an example don't enter text edit mode and open the keyboard, that is jarring.
	// In fact, maybe don't enter that either after selecting a data shape» (da-zz9rn); 2026-10-28: «pressing enter on
	// the description box should close the keyboard, not save the field» (da-uz2td).
	test('on a phone Enter in a new field\'s boxes puts the keyboard away and makes nothing, and its kind opens none', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await openField(page);
			await nameField(page, 'tea');
			assert.equal(await typing(page), false, 'setup opened the keyboard');
			for (const box of ['input.field', 'input.description']) {
				const input = page.locator(`${BASICS} ${box}`);
				await input.click();
				await input.press('Enter');
				assert.equal(await typing(page), false, `the focus is in ${box} still`);
				// A phone's key reads Done, and is Enter: «next» would move the focus without one.
				assert.equal(await input.getAttribute('enterkeyhint'), 'done');
			}
			assert.equal(await page.locator(BASICS).count(), 1);
			assert.deepEqual(JSON.parse((await app.run(['fields', '--json'])).stdout), [], 'Enter made tea');
			await chooseKind(page, 'occur');
			assert.equal(await typing(page), false, 'a kind opened the keyboard');
			assert.deepEqual(app.errors, []);
		}, PHONE);
	});
});

// A test that throws with a place open fails with what it threw, not with
// the making's «Target page closed» as its page is closed under it (da-w3y9q).
test('a test that throws with the place open fails as itself', async () => {
	await assert.rejects(
		withApp(async ({ page }) => {
			await openField(page, 'coffee');
			await page.locator(BASICS).waitFor();
			throw new Error('the real assertion');
		}),
		/the real assertion/
	);
});

// The foot of a field's Basics (da_pv312ken): the setup form's status line, and its Revert and Redo (da-hda4j), vividn,
// 2026-10-26: «clicking revert goes back to the unsaved settings, or if already at a save checkpoint undoes the spec to
// the previous save (maybe we also then need a [redo] button for undoing that revert??)», and how far: «whole saved
// history».
describe('the foot of its Basics', () => {
	const shared = sharedApp(DESKTOP);
	const foot = (page) => page.locator(`${BASICS} [data-status]`);
	const description = (page) => page.locator(`${BASICS} input.description`);
	const walk = (page, way) => page.locator(`${BASICS} [data-walk="${way}"]`);
	const status = async (page) => [await foot(page).locator('.word').innerText(), await foot(page).locator('[data-tracking]').allInnerTexts()];

	test('says TRACKED, IGNORED or FINISHED, and its button stops or starts tracking at once; a finished field has none', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			// The app's clock is held, and two rows of one field at one instant collide.
			const run = async (...argv) => (await app.clock.forward(1000), app.run(argv));
			await run('setup', 'my x', '--verb', 'occur');
			await run('track', 'done', '--verb', 'occur');
			await run('finish', 'done');
			await app.redraw();
			await openField(page, 'my x', 'square');
			assert.deepEqual(await status(page), ['TRACKED', ['stop tracking']]);
			for (const [verb, now] of [['ignore', ['IGNORED', ['start tracking']]], ['track', ['TRACKED', ['stop tracking']]]]) {
				await app.clock.forward(1000);
				// The title is the command, as it works when typed (da-oxaij).
				assert.equal(await foot(page).locator('[data-tracking]').getAttribute('title'), `${verb} "my x"`);
				await foot(page).locator('[data-tracking]').click();
				await until(() => status(page), (s) => s.join() === now.join());
				assert.equal((await app.echoes()).at(-1), `${verb} "my x"`);
			}
			// da-5n7zh: a finish is for good, so nothing here offers to undo it.
			await openField(page, 'done', 'square');
			assert.deepEqual(await status(page), ['FINISHED', []]);
			assert.deepEqual(app.errors, []);
		});
	});

	test('Revert drops edits not saved yet; with none it steps back through every version, the CLI\'s too, and Redo forward; a save ends the walk', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			const enabled = async () => [await walk(page, 'revert').isEnabled(), await walk(page, 'redo').isEnabled()];
			const described = async () => (await specOf(app, 'tea')).description ?? '';
			await app.run(['track', 'tea', '--verb', 'occur']);
			for (const said of ['one', 'two']) await app.run(['setup', 'tea', '--description', said]);
			await app.redraw();
			await openField(page, 'tea', 'square');
			await until(enabled, (e) => e.join() === 'true,false');
			assert.equal(await description(page).inputValue(), 'two');

			// Edits held: Revert drops them and writes nothing, then or on leaving.
			const before = (await app.echoes()).length;
			await description(page).fill('three');
			await walk(page, 'revert').click();
			await until(() => description(page).inputValue(), (v) => v === 'two');
			await page.locator(`${W} [data-back-to-page]`).click();
			await app.idle();
			assert.equal((await app.echoes()).length, before, 'dropping the edits ran something');
			assert.equal(await described(), 'two');

			// With none: back a version a press, to the first, as `revert SPEC --to-version N`, and forward again.
			await page.locator(`${W} button[data-square]`).click();
			await until(enabled, (e) => e.join() === 'true,false');
			const { hid } = JSON.parse((await app.run(['history', 'spec:tea', '--json'])).stdout)[0];
			for (const [way, shown, version] of [['revert', 'one', 2], ['revert', '', 1], ['redo', 'one', 2], ['redo', 'two', 3]]) {
				await walk(page, way).click();
				await until(() => description(page).inputValue(), (v) => v === shown);
				assert.equal((await app.echoes()).at(-1), `revert ${hid} --to-version ${version}`);
				assert.equal(await described(), shown);
				assert.deepEqual(await enabled(), [version > 1, version < 3], `at version ${version}`);
			}

			// A save, made by leaving, is a new save point: the walk ahead of it is gone.
			await walk(page, 'revert').click();
			await until(() => description(page).inputValue(), (v) => v === 'one');
			await description(page).fill('four');
			await page.locator(`${W} [data-back-to-page]`).click();
			await until(described, (d) => d === 'four');
			await page.locator(`${W} button[data-square]`).click();
			await until(enabled, (e) => e.join() === 'true,false');
			assert.equal(await description(page).inputValue(), 'four');
			assert.deepEqual(app.errors, []);
		});
	});
});

describe("a new field's Basics in the database's colors", () => {
	// vividn, 2026-10-28 (da-c0laf): «many of the components (for example the
	// buttons to select field shape) seem to take their background color from
	// the deault db rather than the current db, so the color clashes».
	/** The hue of an `rgb(...)` string, in degrees. */
	const hue = (rgb) => {
		const [r, g, b] = rgb.match(/\d+/g).map(Number);
		const max = Math.max(r, g, b);
		const c = max - Math.min(r, g, b);
		const h = max === r ? (g - b) / c : max === g ? (b - r) / c + 2 : (r - g) / c + 4;
		return (h * 60 + 360) % 360;
	};
	/** How far apart two hues are, around the wheel. */
	const apart = (a, b) => Math.min(Math.abs(a - b), 360 - Math.abs(a - b));
	/** The page's ground and each shape button's, in `query`'s database. */
	async function painted(query) {
		let seen;
		await withApp(async ({ page }) => {
			await openField(page);
			await nameField(page, 'thing');
			await page.locator(`${BASICS} .verb`).first().waitFor();
			seen = {
				page: await page.evaluate(() => getComputedStyle(document.body).backgroundColor),
				shapes: await page.locator(`${BASICS} .verb`).evaluateAll((all) => all.map((b) => getComputedStyle(b).backgroundColor))
			};
		}, { ...DESKTOP, query });
		return seen;
	}

	test("the shape buttons' ground takes the page's hue, in each database", async () => {
		const datum = await painted('');
		const work = await painted('?db=work');
		assert.notEqual(work.page, datum.page, 'the two databases are one colour');
		for (const db of [datum, work]) {
			assert.equal(db.shapes.length, VERBS.length);
			// An 8-bit channel at this lightness holds a hue to a few degrees.
			for (const shape of db.shapes) assert.ok(apart(hue(shape), hue(db.page)) < 8, `a shape is ${shape} on a page of ${db.page}`);
		}
		assert.notEqual(work.shapes[0], datum.shapes[0], "the shapes are the default database's in both");
	});
});
