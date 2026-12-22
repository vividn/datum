// The field form's Placement tab (da-btyvj): drag a field's lane on
// today's real dayview band, optionally anchored to a neighbour (⚓).
//
// Every assertion reads what was WRITTEN — `setup F --json`, `fields --json`,
// `dayview --show json` — and never the pixels a drag leaves behind: a
// driven drag sends its moves faster than frames are drawn, so a picture
// read after it can look exactly like «the feature is missing».

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import { SHAPES } from './support/iphone.mjs';
import { ONE_PANE } from './support/layout.mjs';
import { editedSpec, placeOf } from '../src/lib/track.ts';
import { FIELD_FORM as MODAL, leaveField, nameField, openField, setupCommand } from './support/field.mjs';
import { pinch } from './support/daystrip.mjs';

/** The box a tap draws round a mark (da-r6wwe): none at rest. */
const BOX = `${MODAL} .placement .box`;
/** A field's marks on the band, the ones a press takes. */
const marks = (field) => `${MODAL} .placement .band g.field[data-field="${field}"] :is(.block, .point-bg)`;
/** The band's day height in pixels (`H` in Placement.svelte), two thirds of the 160 it was (da-y72v8): 22px is 0.2 of a day. */
const H = 110;
const round = (n) => Math.round(n * 1000) / 1000;
/** A slider of the placement (da-rmzxy), by its class: `size`, `width` or `y`. */
const SLIDER = (name) => `${MODAL} .placement input[type="range"].${name}`;
/** What a slider reads. */
const slider = async (page, name) => Number(await page.locator(SLIDER(name)).inputValue());
/** Move a slider to `v`, an input event as a hand's. */
const slide = (page, name, v) => page.locator(SLIDER(name)).fill(String(v));

describe('the spec it saves', () => {
	const base = {
		field: 'coffee', verb: 'occur', color: null, description: null,
		allowed_states: null, state_colors: {}, y: 0.3, height: 0.2
	};
	const edit = (place) => ({ verb: 'occur', color: '', description: '', states: [], place });

	test('untouched, the placement goes back as it came — unset keys stay unset', () => {
		assert.deepEqual(placeOf(base), { y: 0.3, height: 0.2 });
		assert.deepEqual(editedSpec(base, edit(placeOf(base))), base);
		const bare = { ...base, y: undefined, height: undefined };
		assert.equal('y' in editedSpec(bare, edit(placeOf(bare))), false);
	});

	test('tied writes the triple and drops y/height; freed drops the triple', () => {
		const tied = editedSpec(base, edit({ relative_to: 'mood', anchor_pos_ratio: 1, anchor_size_ratio: 0.5 }));
		assert.equal('y' in tied || 'height' in tied, false);
		assert.deepEqual([tied.relative_to, tied.anchor_pos_ratio, tied.anchor_size_ratio], ['mood', 1, 0.5]);
		const freed = editedSpec(tied, edit({ y: 0.1, height: 0.2 }));
		assert.equal('relative_to' in freed || 'anchor_pos_ratio' in freed || 'anchor_size_ratio' in freed, false);
		assert.deepEqual([freed.y, freed.height], [0.1, 0.2]);
	});

	test('whether the pictures draw it is placement too: kept when hidden, gone when the eye opens', () => {
		const hidden = { ...base, render: false };
		assert.equal(placeOf(hidden).render, false);
		assert.equal(editedSpec(hidden, edit(placeOf(hidden))).render, false);
		assert.equal('render' in editedSpec(hidden, edit({ y: 0.3, height: 0.2 })), false);
	});

	test("a field's labels are placement too: kept when set, dropped when the form leaves none (da-cepjy)", () => {
		const labelled = { ...base, labels: [{ show: 'weight', at: 'over' }, { show: 'at', at: 'under' }] };
		assert.deepEqual(placeOf(labelled), { y: 0.3, height: 0.2, labels: labelled.labels });
		assert.deepEqual(editedSpec(labelled, edit(placeOf(labelled))), labelled);
		const back = JSON.parse(JSON.stringify(editedSpec(labelled, edit({ y: 0.3, height: 0.2 }))));
		assert.equal('labels' in back, false);
	});

	test("an occur dot's size is placement too: kept when set, dropped when the tab leaves it at 1", () => {
		const sized = { ...base, symbol_scale: 2, symbol_aspect: 0.5 };
		assert.deepEqual(placeOf(sized), { y: 0.3, height: 0.2, symbol_scale: 2, symbol_aspect: 0.5 });
		const back = JSON.parse(JSON.stringify(editedSpec(sized, edit({ y: 0.3, height: 0.2, symbol_scale: undefined }))));
		assert.equal('symbol_scale' in back || 'symbol_aspect' in back, false);
	});
});

describe('the Placement tab', () => {
	before(startApp);
	after(stopApp);
	const shared = sharedApp();
	// `main` as a draft of ONE CLI widget: nothing here reads the day frame,
	// and drawing it costs what a boot did (da-m1m9a).
	const onSeam = (fn) => shared.solo(fn, ONE_PANE);

	const spec = async (app, field) => JSON.parse((await app.run(['setup', field, '--json'])).stdout);
	const lane = async (app, field) =>
		JSON.parse((await app.run(['fields', '--json'])).stdout).find((f) => f.field === field);
	const setPlace = async (app, field, place) => {
		const r = await app.run(['setup', field, '--from-json', JSON.stringify({ ...(await spec(app, field)), ...place })]);
		assert.equal(r.code, 0, r.stderr);
	};

	/** Open `field`'s spec, its placement on Basics in view (da-i9upr); resolves to `{ saved }`, the pending save — boxed, or awaiting this would await the save. */
	async function openPlacement(page, field) {
		const { saved } = await openField(page, field);
		await page.locator(`${MODAL} .placement .band svg`).waitFor();
		await page.locator(`${MODAL} .placement .band`).evaluate((el) => el.scrollIntoView({ block: 'center' }));
		return { saved };
	}

	/** The middle of `field`'s latest mark: read in one go, as a redraw replaces the marks. */
	async function middle(page, field) {
		const at = await page.waitForFunction((sel) => {
			const r = [...document.querySelectorAll(sel)].at(-1)?.getBoundingClientRect();
			return r && [r.x + r.width / 2, r.y + r.height / 2];
		}, marks(field));
		return at.jsonValue();
	}

	/** Press at `x`,`y` and drag by `dx`,`dy`. */
	async function pull(page, [x, y], dx, dy) {
		await page.mouse.move(x, y);
		await page.mouse.down();
		await page.mouse.move(x + dx / 2, y + dy / 2);
		await page.mouse.move(x + dx, y + dy);
		await page.mouse.up();
	}

	/** Press the middle of `field`'s latest mark and drag it by `dy`. */
	const drag = async (page, field, dy) => pull(page, await middle(page, field), 0, dy);

	/** Tap `field`'s latest mark, which draws the box round it. */
	async function tap(page, field) {
		const [x, y] = await middle(page, field);
		await page.mouse.click(x, y);
		await page.locator(BOX).waitFor();
	}

	/** Where a handle of the box is drawn: `top`/`bottom` on a bar, `sx,sy` on a dot. */
	async function handle(page, name) {
		const r = await page.locator(`${BOX} [data-handle="${name}"]`).boundingBox();
		return [r.x + r.width / 2, r.y + r.height / 2];
	}

	/** What the band holds over its picture besides the fields' names: nothing at rest, whatever it is called. */
	const overlays = (page) =>
		page.locator(`${MODAL} .placement .band`).evaluate((band) => [...band.children].filter((c) => !(c instanceof SVGElement) && !c.matches('.name')).length);

	/** The marks' top and bottom on the page. */
	const extent = (page, field) =>
		page.locator(marks(field)).evaluateAll((els) => {
			const rs = els.map((b) => b.getBoundingClientRect());
			return [Math.min(...rs.map((r) => r.top)), Math.max(...rs.map((r) => r.bottom))];
		});

	/** Click the context button until it says `label`, and wait for the band drawn around what it names (`dayview --context`). */
	async function turn(page, label) {
		const around = page.locator(`${MODAL} .placement button.around`);
		for (let i = 0; i < 3 && (await around.innerText()).trim() !== label; i++) await around.click();
		assert.equal((await around.innerText()).trim(), label);
		const context = { context: 'none', current: 'now', '6 hours': '6h' }[label];
		await page.locator(`${MODAL} .placement .band svg[data-context="${context}"]`).waitFor();
	}

	/** The reset of the size and place (da-rmzxy), which has nothing to undo until one is chosen. */
	const LANE_RESET = `${MODAL} .placement button[aria-label="reset the size and place"]`;

	/** Save, and leave the place: Save stays on the spec (da-hda4j). */
	async function done(page, saved) {
		await setupCommand(page);
		const result = await saved;
		assert.equal(result.code, 0, result.stderr);
		await leaveField(page);
	}

	test('a field nobody placed has nothing to reset, and dragging writes `y`; an edge writes `height`; the reset takes both back', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.run(['track', 'coffee', '--verb', 'start']);
			await app.run(['start', 'coffee', '-t', '-30']);
			const hashed = await lane(app, 'coffee');
			assert.equal((await spec(app, 'coffee')).y, undefined, 'nothing chose a lane yet');

			let { saved } = await openPlacement(page, 'coffee');
			assert.equal(await page.locator(LANE_RESET).isDisabled(), true);
			assert.ok(Math.abs((await slider(page, 'y')) - (hashed.y + 0.06)) < 0.002, 'the y slider at its centre');
			assert.ok(Math.abs((await slider(page, 'size')) - 0.12) < 0.002, 'the size slider at its height');
			// Where the hash put it is where the lane is drawn.
			const band = await page.locator(`${MODAL} .placement .band`).boundingBox();
			const [top] = await extent(page, 'coffee');
			assert.ok(Math.abs(top - band.y - 1 - hashed.y * H) < 1.5, `${top - band.y} vs ${hashed.y * H}`);
			assert.equal(await overlays(page), 0, 'no box at rest');

			// A tap draws a thin box round the bar, hinted at its top and bottom centre, and moves nothing.
			await tap(page, 'coffee');
			assert.equal(await page.locator(LANE_RESET).isDisabled(), true, 'a tap chooses nothing');
			const look = await page.locator(BOX).evaluate((box) => {
				const hints = [...box.querySelectorAll('.handle')].map((h) => {
					const r = h.getBoundingClientRect();
					const drawn = getComputedStyle(h, '::after');
					// The hint is drawn centred on its `top` down the handle, which may stand outward of it.
					return { name: h.dataset.handle, x: r.x + r.width / 2, y: r.y + parseFloat(drawn.top), drawn: parseFloat(drawn.width), hit: r };
				});
				const r = box.getBoundingClientRect();
				return { border: parseFloat(getComputedStyle(box).borderTopWidth), x: r.x + r.width / 2, top: r.top, bottom: r.bottom, hints };
			});
			assert.ok(look.border >= 1 && look.border <= 2, `a thin line: ${look.border}px`);
			assert.deepEqual(look.hints.map((h) => h.name), ['top', 'bottom']);
			for (const [h, y] of [[look.hints[0], look.top], [look.hints[1], look.bottom]]) {
				// Placed in the box's padding, inside its line: within the line's width of its edge.
				assert.ok(Math.abs(h.x - look.x) < 1 && Math.abs(h.y - y) <= look.border + 0.5, `${h.name} at the centre of its edge: ${[h.x, h.y]} vs ${[look.x, y]}`);
				// da-t038c, vividn, 2026-11-05: «when a bar is selected make the handles both visually bigger and easier to grab with the thumb».
				assert.ok(h.drawn >= 10 && h.drawn <= 16, `${h.name} drawn larger than the dot's, still a hint: ${h.drawn}px`);
				assert.ok(h.hit.width >= 44 && h.hit.height >= 44, `${h.name} takes a thumb: ${h.hit.width}×${h.hit.height}`);
			}
			// The lane is 0.12 of the day, thinner than a thumb: each reaches a quarter of it in, its middle half still the bar's.
			const quarter = (look.bottom - look.top) / 4;
			assert.ok(look.hints[0].hit.bottom <= look.top + quarter + look.border + 0.5 && look.hints[1].hit.top >= look.bottom - quarter - look.border - 0.5, `the handles reach into the middle: ${[look.hints[0].hit.bottom, look.hints[1].hit.top]} in ${[look.top, look.bottom]}`);
			await page.mouse.click(band.x + 4, band.y + (hashed.y < 0.5 ? H - 4 : 4));
			assert.equal(await page.locator(BOX).count(), 0, 'a tap off the field clears it');

			const dir = hashed.y < 0.5 ? 1 : -1;
			await drag(page, 'coffee', dir * 0.2 * H);
			assert.equal(await page.locator(LANE_RESET).isDisabled(), false);
			await done(page, saved);
			let shown = await spec(app, 'coffee');
			assert.equal(shown.y, round(hashed.y + dir * 0.2));
			assert.equal(shown.height, 0.12);

			({ saved } = await openPlacement(page, 'coffee'));
			await tap(page, 'coffee');
			await pull(page, await handle(page, 'bottom'), 0, 0.1 * H);
			await done(page, saved);
			const moved = shown.y;
			shown = await spec(app, 'coffee');
			assert.equal(shown.y, moved, 'an edge leaves the lane where it is');
			assert.equal(shown.height, round(0.12 + 0.1));
			assert.equal(shown.relative_to, undefined);

			({ saved } = await openPlacement(page, 'coffee'));
			await page.locator(LANE_RESET).click();
			assert.equal(await page.locator(LANE_RESET).isDisabled(), true);
			await done(page, saved);
			shown = await spec(app, 'coffee');
			assert.deepEqual([shown.y, shown.height], [undefined, undefined], 'back to the lane its name puts it in');
		});
	});

	// da-w5l2f, vividn, 2026-11-11: «dragging up and down anywhere within the placement tool should change the y placement of the data, not just when you start on a moment dot or bar».
	test('a drag that starts off every mark moves the lane as one on a mark does; a tap there, or a drag on a control, moves nothing', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.run(['track', 'coffee', '--verb', 'start']);
			await app.run(['start', 'coffee', '-t', '-30']);
			const hashed = await lane(app, 'coffee');
			const { saved } = await openPlacement(page, 'coffee');
			/** The lane's top, as the y slider reads its centre. */
			const y = async () => round((await slider(page, 'y')) - 0.06);
			const before = await y();

			// Near the start of the day, outside the lane on the side it has room to move to: no mark of the field is there.
			const dir = hashed.y < 0.5 ? 1 : -1;
			const band = await page.locator(`${MODAL} .placement .band`).boundingBox();
			const empty = [band.x + 4, band.y + 1 + (hashed.y + (dir > 0 ? 0.17 : -0.05)) * H];
			const onMark = await page.evaluate(([x, y]) => document.elementsFromPoint(x, y).some((el) => el.closest('g.field[data-field="coffee"]')), empty);
			assert.equal(onMark, false, 'the press is off every mark of the field');

			await page.mouse.click(...empty);
			assert.equal(await page.locator(LANE_RESET).isDisabled(), true, 'a tap off the marks moves nothing');
			assert.equal(await page.locator(BOX).count(), 0, 'nor selects anything');

			const around = await page.locator(`${MODAL} .placement button.around`).boundingBox();
			await pull(page, [around.x + around.width / 2, around.y + around.height / 2], 0, dir * 0.2 * H);
			assert.equal(await page.locator(LANE_RESET).isDisabled(), true, 'a drag on a control moves nothing');
			assert.equal(await y(), before);

			// A sideways part is ignored, as on a mark.
			await pull(page, empty, 30, dir * 0.2 * H);
			const off = await y();
			assert.ok(Math.abs(off - round(hashed.y + dir * 0.2)) < 0.002, `moved by the drag: ${before} → ${off}`);

			await page.locator(LANE_RESET).click();
			await page.locator(`${MODAL} .placement .band[data-drawn]`).waitFor();
			await drag(page, 'coffee', dir * 0.2 * H);
			assert.equal(await y(), off, 'by as much as a drag of the mark');

			await page.locator(LANE_RESET).click();
			await page.locator(`${MODAL} .placement .band[data-drawn]`).waitFor();
			await pull(page, empty, 0, dir * 0.2 * H);
			await done(page, saved);
			const shown = await spec(app, 'coffee');
			assert.deepEqual([shown.y, shown.height], [round(hashed.y + dir * 0.2), 0.12], 'and saved as one is');
		});
	});

	// da-1r506: a `y` with no `height` is its band's CENTRE, so the lane is
	// where `fields --json` resolves it, half a default height above `y`.
	test('a `y` set with no `height` is drawn where the band is, centred on it', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.run(['track', 'coffee', '--verb', 'start']);
			await setPlace(app, 'coffee', { y: 0.5 });
			await app.run(['start', 'coffee', '-t', '-30']);
			const resolved = await lane(app, 'coffee');
			assert.equal(round(resolved.y), 0.44, 'the band spans 0.44–0.56');

			const { saved } = await openPlacement(page, 'coffee');
			const band = await page.locator(`${MODAL} .placement .band`).boundingBox();
			const [top] = await extent(page, 'coffee');
			assert.ok(Math.abs(top - band.y - 1 - resolved.y * H) < 1.5, `${top - band.y} vs ${resolved.y * H}`);
			assert.ok(Math.abs((await slider(page, 'y')) - 0.5) < 0.002, 'the y slider at the band\'s centre');
			await leaveField(page);
			assert.equal(await saved, null);
		});
	});

	// da-gq232: a field the database knows nothing of has no row in `fields
	// --json`, and its box stood at the top of the day.
	test('a new field is boxed where its name will put it, and a name entered after it where that one will', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			const { saved } = await openField(page, 'brandnew', 'start');
			await page.locator(`${MODAL} .placement .band svg`).waitFor();
			/** The sample drawn (da-srrqd) comes to stand at `name`'s lane, as `fields NAME` resolves it, and the y slider at its centre. */
			const boxedAt = async (name) => {
				const [row] = JSON.parse((await app.run(['fields', name, '--json'])).stdout);
				await page
					.waitForFunction(
						([name, px, mid]) => {
							const blocks = [...document.querySelectorAll(`.placement .band g.field[data-field="${name}"] rect.block`)];
							const top = Math.min(...blocks.map((b) => Number(b.getAttribute('y'))));
							return Math.abs(Number(document.querySelector('.placement input.y')?.value) - mid) < 0.002 && Math.abs(top - px) < 1.5;
						},
						[name, row.y * H, row.y + row.height / 2],
						{ timeout: 5000 }
					)
					.catch(() => assert.fail(`never: ${name}'s box and sample at y ${row.y}`));
				return row.y;
			};
			assert.ok((await boxedAt('brandnew')) > 0.05, 'not the top of the day');
			// Its × starts over (da-4ta1k): a new name, its shape chosen again.
			await nameField(page, 'walkabout');
			await page.locator(`${MODAL} button[data-verb="start"]`).click();
			const y = await boxedAt('walkabout');
			assert.equal(await page.locator(LANE_RESET).isDisabled(), true, 'nobody chose its lane');

			await done(page, saved);
			const declared = await lane(app, 'walkabout');
			assert.equal((await spec(app, 'walkabout')).y, undefined, 'saved with no lane of its own');
			assert.equal(declared.y, y);
		});
	});

	const FORM_OF = (field) => `.field-form[aria-label="the spec of ${field}"]:not(.beside *)`;
	const PICKER = `${MODAL} .placement select[aria-label="anchor to a field"]`;
	const BE_ANCHOR = `${MODAL} .placement button.be-anchor`;

	// da-y72v8, vividn, 2026-10-28: «have a toggleble button next to the "context" button: [⚓ be anchor]. Only show
	// this button for on/off and switch fields». Both under the band since da-rmzxy.
	test('«⚓ be anchor» stands with the context button on an on/off or a switch field, and not on an occurrence', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			for (const [field, verb, shown] of [['pill', 'occur', 0], ['light', 'start', 1], ['mood', 'switch', 1]]) {
				await app.run(['track', field, '--verb', verb]);
				const { saved } = await openPlacement(page, field);
				assert.equal(await page.locator(BE_ANCHOR).count(), shown, verb);
				// On the context button's line, under the band.
				if (shown) assert.equal(await page.locator(`${MODAL} .placement .foot:has(button.around) button.be-anchor`).count(), 1);
				await leaveField(page);
				assert.equal(await saved, null);
			}
		});
	});

	// da-w5ruf: anchoring is asked for. A field allows it, or names what is
	// anchored to it; the ⚓ picker offers only those, and «⚓ mood ×» opens
	// mood's setup on «mood» and frees the lane on ×.
	test('the ⚓ picker offers only the fields that allow anchoring, and is not drawn when none do', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			for (const f of ['mood', 'energy', 'coffee']) await app.run(['track', f, '--verb', 'switch']);
			await setPlace(app, 'mood', { y: 0.2, height: 0.25 });
			await setPlace(app, 'energy', { y: 0.5, height: 0.2 });

			let { saved } = await openPlacement(page, 'coffee');
			assert.equal(await page.locator(PICKER).count(), 0, 'no field allows anchoring');
			await leaveField(page);
			await saved;

			// mood allows it by its toggle, which the save stores on its spec.
			({ saved } = await openPlacement(page, 'mood'));
			const toggle = page.locator(BE_ANCHOR);
			assert.equal(await toggle.getAttribute('aria-pressed'), 'false');
			await toggle.click();
			assert.equal(await toggle.getAttribute('aria-pressed'), 'true');
			await done(page, saved);
			assert.equal((await spec(app, 'mood')).anchorable, true);

			({ saved } = await openPlacement(page, 'coffee'));
			const offered = await page.locator(`${PICKER} option`).evaluateAll((os) => os.map((o) => o.value));
			assert.deepEqual(offered, ['', 'mood'], 'energy does not allow it');
			// The empty box says what it is for (da-y72v8), where it was a bare ⚓.
			assert.match(await page.locator(`${PICKER} option[value=""]`).innerText(), /\w/);
			await leaveField(page);
			await saved;

			// Turned off again, the save takes it off the spec.
			({ saved } = await openPlacement(page, 'mood'));
			await page.locator(BE_ANCHOR).click();
			await done(page, saved);
			assert.equal((await spec(app, 'mood')).anchorable, undefined);
			({ saved } = await openPlacement(page, 'coffee'));
			assert.equal(await page.locator(PICKER).count(), 0, 'mood no longer allows it');
			await leaveField(page);
			await saved;
		});
	});

	test('a field with fields anchored to it names them as links, and has no toggle', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			for (const f of ['body', 'mood', 'energy']) await app.run(['track', f, '--verb', 'switch']);
			await setPlace(app, 'body', { y: 0.2, height: 0.5 });
			await setPlace(app, 'mood', { relative_to: 'body', anchor_pos_ratio: 0, anchor_size_ratio: 0.5 });
			await setPlace(app, 'energy', { relative_to: 'body', anchor_pos_ratio: 0.5, anchor_size_ratio: 0.5 });

			await openPlacement(page, 'body');
			assert.equal(await page.locator(BE_ANCHOR).count(), 0);
			assert.deepEqual(await page.locator(`${MODAL} .anchorees button.link`).allInnerTexts(), ['energy', 'mood']);
			await page.locator(`${MODAL} .anchorees button`, { hasText: 'mood' }).click();
			await page.locator(FORM_OF('mood')).waitFor();
			assert.match(await page.locator(`${MODAL} .placement .anchor`).innerText(), /⚓ body\s*×/);
			await leaveField(page);
		});
	});

	test('«⚓ body ×»: body opens its setup, × frees the lane where it stands', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			for (const f of ['body', 'mood']) await app.run(['track', f, '--verb', 'switch']);
			await setPlace(app, 'body', { y: 0.2, height: 0.5 });
			await setPlace(app, 'mood', { relative_to: 'body', anchor_pos_ratio: 0.5, anchor_size_ratio: 0.2 });

			let { saved } = await openPlacement(page, 'mood');
			await page.locator(`${MODAL} .placement .anchor button.link`).click();
			await page.locator(FORM_OF('body')).waitFor();
			await leaveField(page);
			await saved;

			({ saved } = await openPlacement(page, 'mood'));
			await page.locator(`${MODAL} .placement button.unanchor`).click();
			assert.equal(await page.locator(`${MODAL} .placement .anchor`).count(), 0);
			await done(page, saved);
			const shown = await spec(app, 'mood');
			assert.equal(shown.relative_to, undefined);
			// body 0.2 + 0.5 × 0.5, 0.5 × 0.2 tall.
			assert.deepEqual([shown.y, shown.height], [0.45, 0.1]);
		});
	});

	// The anchor triple is all set or none: an anchored lane's reset writes the whole lane as ratios, and a field
	// saved so is drawn there, not free at its name's hash.
	test("an anchored lane's reset puts it on the anchor's whole lane, where it is drawn once saved", async () => {
		await onSeam(async (app) => {
			const { page } = app;
			for (const f of ['body', 'mood']) await app.run(['track', f, '--verb', 'switch']);
			await setPlace(app, 'body', { y: 0.2, height: 0.5 });
			await setPlace(app, 'mood', { relative_to: 'body', anchor_pos_ratio: 0.5, anchor_size_ratio: 0.2 });

			const { saved } = await openPlacement(page, 'mood');
			await page.locator(LANE_RESET).click();
			assert.equal(await page.locator(LANE_RESET).isDisabled(), true, 'nothing left to reset');
			await done(page, saved);
			const shown = await spec(app, 'mood');
			assert.deepEqual([shown.relative_to, shown.anchor_pos_ratio, shown.anchor_size_ratio], ['body', 0, 1]);
			const [drawn, anchor] = [await lane(app, 'mood'), await lane(app, 'body')];
			assert.deepEqual([drawn.y, drawn.height], [anchor.y, anchor.height], 'drawn on body\'s whole lane');
		});
	});

	test("anchored, the band is the anchor's lane at full scale: a drag writes the ratios, and the lane moves with its anchor", async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.run(['track', 'mood', '--verb', 'switch']);
			await setPlace(app, 'mood', { y: 0.2, height: 0.25, anchorable: true });
			await app.run(['track', 'coffee', '--verb', 'start']);
			await setPlace(app, 'coffee', { y: 0.6, height: 0.1 });
			await app.run(['start', 'coffee', '-t', '-30']);

			const { saved } = await openPlacement(page, 'coffee');
			await page.locator(PICKER).selectOption('mood');
			// 0.6 was under mood: it is put inside it, at its foot, 0.1 of 0.25 tall.
			assert.match(await page.locator(`${MODAL} .placement .anchor`).innerText(), /mood[\s\S]*on · ×0\.4/);
			// The bar's box is drawn in mood's frame: 0.4 of the band, at its foot.
			await tap(page, 'coffee');
			const band = await page.locator(`${MODAL} .placement .band`).boundingBox();
			const box = await page.locator(BOX).boundingBox();
			assert.ok(Math.abs(box.height - 0.4 * H) < 1.5, `the lane is 0.4 of mood, drawn ${box.height}px of ${H}`);
			assert.ok(Math.abs(box.y + box.height - (band.y + 1 + H)) < 1.5, 'at the foot of the band');
			// Up 0.2 of the band is up 0.2 of mood's lane, not of the day.
			await drag(page, 'coffee', -0.2 * H);
			await done(page, saved);

			const shown = await spec(app, 'coffee');
			assert.equal(shown.y, undefined);
			assert.equal(shown.height, undefined);
			assert.deepEqual([shown.relative_to, shown.anchor_pos_ratio, shown.anchor_size_ratio], ['mood', 0.4, 0.4]);

			const drawnAt = async () => {
				const layout = JSON.parse((await app.run(['dayview', '--day-height', '100', '--show', 'json'])).stdout);
				return layout.days.at(-1).fields.find((f) => f.field === 'coffee').cross_offset;
			};
			assert.ok(Math.abs((await drawnAt()) - 30) < 1e-6, 'mood 0.2 + 0.25 × 0.4');
			await setPlace(app, 'mood', { y: 0.5 });
			assert.ok(Math.abs((await drawnAt()) - 60) < 1e-6, 'the anchor moved, and so did coffee');

			// Anchored to a field with no spec, the resolver draws it free: the tab
			// says both — what the spec names, and where it is actually drawn.
			await setPlace(app, 'coffee', { relative_to: 'nobody' });
			const { saved: dismissed } = await openPlacement(page, 'coffee');
			assert.match(await page.locator(`${MODAL} .placement .anchor`).innerText(), /⚓ nobody/);
			// It names the anchor, and the y slider stands where it is drawn instead.
			assert.equal(await page.locator(`${MODAL} .placement .anchor .relation`).count(), 1);
			const free = await lane(app, 'coffee');
			assert.ok(Math.abs((await slider(page, 'y')) - (free.y + free.height / 2)) < 0.002, 'the y slider at the lane drawn');
			await leaveField(page);
			assert.equal(await dismissed, null);
		});
	});

	// da-c1b6m: an occur field's box is drawn round the dot tapped
	// (da-r6wwe), its corners hinted. A drag of a dot moves the lane, a
	// handle sizes the dot about its centre, and the CLI draws the dot
	// exactly as tall as the box — here, and in every view: the standard
	// dot, whatever the lane (da-ijjjn).
	test("an occur field's tapped dot is boxed, its handles size it; a drag of it moves it; the lock keeps its shape and reset makes it round again", async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.run(['track', 'coffee', '--verb', 'occur']);
			await setPlace(app, 'coffee', { y: 0.3, height: 0.2 });
			// Not today: today's band draws its sample dots instead (da-srrqd), the box round the latest.
			await app.run(['occur', 'coffee', '-d', '-2', '-t', '1000']);

			let { saved } = await openPlacement(page, 'coffee');
			const dots = page.locator(`${MODAL} .band g.field[data-field="coffee"] .point-fg`);
			assert.equal(await dots.count(), 8, 'the sample');
			// da-rmzxy: a size slider and a y slider, the width's not out while the dot is locked and round.
			assert.deepEqual([await page.locator(SLIDER('size')).count(), await page.locator(SLIDER('y')).count(), await page.locator(SLIDER('width')).count()], [1, 1, 0]);
			assert.equal(await overlays(page), 0, 'no box at rest');
			await tap(page, 'coffee');
			assert.equal(await page.locator(`${BOX}.dot`).count(), 1, 'the box is the dot, not the lane');
			const hints = await page.locator(`${BOX} .handle`).evaluateAll((all) =>
				all.map((h) => [h.dataset.handle, getComputedStyle(h, '::after').content === 'none' ? 0 : parseFloat(getComputedStyle(h, '::after').width)])
			);
			assert.deepEqual(hints.filter(([, w]) => w > 0).map(([n]) => n).sort(), ['-1,-1', '-1,1', '1,-1', '1,1'], 'the corners hinted, the edges not');
			for (const [n, w] of hints) assert.ok(w <= 8, `${n} drawn small: ${w}px`);
			assert.ok(parseFloat(await page.locator(BOX).evaluate((b) => getComputedStyle(b).borderTopWidth)) <= 2, 'a thin line');
			const near = (a, b, what) => assert.ok(Math.abs(a - b) < 1, `${what}: ${a} vs ${b}`);
			/** The box and the dot it is drawn round, each as its centre and size: read at once, as a redraw replaces the dots. */
			const read = () =>
				page.evaluate(() => {
					const at = (el) => {
						const r = el.getBoundingClientRect();
						return { x: r.x + r.width / 2, y: r.y + r.height / 2, w: r.width, h: r.height };
					};
					const box = document.querySelector('.placement .box');
					const dot = [...document.querySelectorAll('.placement .band g.field[data-field="coffee"] .point-fg')].at(-1);
					return { box: at(box), dot: at(dot) };
				});
			const fits = async (w, h, what) => {
				const { box: b, dot: d } = await read();
				near(b.h, h, `${what}: box height`);
				near(b.w, w, `${what}: box width`);
				near(d.h, h, `${what}: dot height`);
				near(d.w, w, `${what}: dot width`);
				near(d.x, b.x, `${what}: centred across`);
				near(d.y, b.y, `${what}: centred down`);
			};
			/** Drag the handle on sides `sx`,`sy` by `dx`,`dy`. */
			const size = async (sx, sy, dx, dy) => pull(page, await handle(page, `${sx},${sy}`), dx, dy);
			// The lane is 0.2 of the day; the dot the standard 0.08 of it.
			const D = 0.08 * H;
			await fits(D, D, 'as saved');
			/** The dot's width and height over the standard's, as the sliders read them (log₂). */
			const dims = async () => [2 ** (await slider(page, 'width')), 2 ** (await slider(page, 'size'))].map((n) => Number(n.toFixed(2)));
			assert.equal(2 ** (await slider(page, 'size')), 1, 'the standard size');

			// The lock is on until it is turned off (da-y72v8).
			const lock = page.locator(`${MODAL} .placement button[aria-label="lock the dot's aspect"]`);
			assert.equal(await lock.getAttribute('aria-pressed'), 'true');
			await lock.click();
			assert.equal(await lock.getAttribute('aria-pressed'), 'false');
			// Unlocked, the width slider slides out over 200 ms, moving the band down: measured once it is still (da-rmzxy).
			await page.waitForFunction(() => document.querySelector('.placement').getAnimations({ subtree: true }).length === 0);
			await size(0, 1, 0, 8);
			await fits(D, D + 16, 'the bottom edge grows it about its centre, its width alone');
			assert.deepEqual(await dims(), [1, Number(((D + 16) / D).toFixed(2))], 'taller, as wide');

			await lock.click();
			await size(1, 0, 8, 0);
			const [w, h] = [D + 16, ((D + 16) * (D + 16)) / D];
			await fits(w, h, 'locked, the right edge grows both');

			const before = (await read()).box.y;
			await drag(page, 'coffee', -0.1 * H);
			near((await read()).box.y, before - 0.1 * H, 'a drag of the dot moves it up');

			await done(page, saved);
			let shown = await spec(app, 'coffee');
			assert.deepEqual([shown.y, shown.height], [0.2, 0.2], 'moving writes the lane; sizing leaves its height');
			assert.ok(Math.abs(shown.symbol_scale - h / D) < 0.01, `scale ${shown.symbol_scale}`);
			assert.ok(Math.abs(shown.symbol_aspect - w / h) < 0.01, `aspect ${shown.symbol_aspect}`);

			// Opened again, the CLI draws it at the saved size: what the box showed.
			({ saved } = await openPlacement(page, 'coffee'));
			await tap(page, 'coffee');
			await fits(w, h, 'drawn by the CLI');
			await page.locator(LANE_RESET).click();
			await fits(D, D, 'reset');
			await done(page, saved);
			shown = await spec(app, 'coffee');
			assert.equal('symbol_scale' in shown || 'symbol_aspect' in shown, false, JSON.stringify(shown));
		});
	});

	// da-cepjy, vividn, 2026-11-11: «let's change the above/below to be a button (+label) / you can add multiple labels /
	// each label has a dropdown for things it can labeled with ... which let's you drag an example label ... around,
	// snapping to a few predefined positions».
	describe('labels on its marks', () => {
		const row = (i) => `${MODAL} .placement .mark-labels .label-row[data-label="${i}"]`;
		/** Drag row `i`'s sample label to the snap dot of `at`, from the label's middle, and let go. */
		async function dragTo(page, i, at) {
			const label = page.locator(`${row(i)} .sample-label`);
			// In view: a mouse off the page reaches nothing, and the sliders made the placement taller (da-rmzxy).
			await page.locator(`${row(i)} svg.sample`).evaluate((el) => el.scrollIntoView({ block: 'center' }));
			const from = await label.boundingBox();
			const to = await page.locator(`${row(i)} .spot[data-spot="${at}"]`).boundingBox();
			await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
			await page.mouse.down();
			await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 4 });
			await page.mouse.up();
			await page.waitForFunction(([sel, at]) => document.querySelector(sel)?.getAttribute('data-at') === at, [`${row(i)} svg.sample`, at]);
		}

		test("«+ label» adds a row showing a key, the field, its time or its state; its dot's label snaps to each of four places", async () => {
			await onSeam(async (app) => {
				const { page } = app;
				await app.run(['track', 'weight', '--verb', 'occur']);
				await setPlace(app, 'weight', { y: 0.3, height: 0.2, data_keys: ['weight=', 'note='] });
				await app.run(['occur', 'weight', '-y', '-t', '07:12', 'weight=75.2', 'note=ok']);
				let { saved } = await openPlacement(page, 'weight');
				const add = page.locator(`${MODAL} .placement .mark-labels button.add`);
				await add.click();
				await add.click();
				const shows = page.locator(`${row(0)} select[data-show]`);
				assert.deepEqual(await shows.locator('option').evaluateAll((os) => os.map((o) => o.value)), ['weight', 'note', 'field', 'at', 'state']);
				// The sample is a real value of the key, and the entry's time for `at`.
				await page.waitForFunction((sel) => document.querySelector(sel)?.textContent === '75.2', `${row(0)} .sample-label`);
				await page.locator(`${row(1)} select[data-show]`).selectOption('at');
				assert.equal(await page.locator(`${row(1)} .sample-label`).textContent(), '07:12');
				assert.deepEqual(await page.locator(`${row(0)} .spot`).evaluateAll((s) => s.map((c) => c.dataset.spot)), ['over', 'under', 'before', 'after']);
				for (const at of ['after', 'under', 'before', 'over', 'under']) await dragTo(page, 0, at);
				await done(page, saved);
				let shown = await spec(app, 'weight');
				assert.deepEqual(shown.labels, [
					{ show: 'weight', at: 'under' },
					{ show: 'at', at: 'over' }
				]);
				// Every picture draws them.
				const drawn = (await app.run(['dayview', '-n', '2'])).stdout.match(/class="point-label [a-z-]+"[^>]*>[^<]*/g) ?? [];
				assert.ok(drawn.some((t) => t.startsWith('class="point-label under"') && t.endsWith('>75.2')), JSON.stringify(drawn));
				assert.ok(drawn.some((t) => t.startsWith('class="point-label over"') && t.endsWith('>07:12')), JSON.stringify(drawn));

				({ saved } = await openPlacement(page, 'weight'));
				await page.locator(`${row(0)} button.remove`).click();
				await page.locator(`${row(0)} button.remove`).click();
				await done(page, saved);
				shown = await spec(app, 'weight');
				assert.equal('labels' in shown, false, JSON.stringify(shown));
			});
		});

		test("an on/off's bar takes its label at ten places: over and under its start, middle and end, inside and outside each end", async () => {
			await onSeam(async (app) => {
				const { page } = app;
				await app.run(['track', 'walk', '--verb', 'start']);
				await setPlace(app, 'walk', { y: 0.3, height: 0.2 });
				const { saved } = await openPlacement(page, 'walk');
				await page.locator(`${MODAL} .placement .mark-labels button.add`).click();
				await page.locator(`${row(0)} select[data-show]`).selectOption('field');
				const spots = await page.locator(`${row(0)} .spot`).evaluateAll((s) => s.map((c) => c.dataset.spot));
				assert.deepEqual(spots, ['over-start', 'over-middle', 'over-end', 'under-start', 'under-middle', 'under-end', 'outside-start', 'inside-start', 'inside-end', 'outside-end']);
				for (const at of [...spots.slice(1), spots[0], 'inside-end']) await dragTo(page, 0, at);
				await done(page, saved);
				assert.deepEqual((await spec(app, 'walk')).labels, [{ show: 'field', at: 'inside-end' }]);
			});
		});
	});

	// da-t038c, vividn, 2026-11-05: «two finger zoom on the placement tool should change the size of the dot/bar».
	test("a pinch sizes a moment's dot, which the size control reads, or an on/off's lane about its middle", async () => {
		await onSeam(async (app) => {
			const { page } = app;
			const D = 0.08 * H;
			await app.run(['track', 'coffee', '--verb', 'occur']);
			await setPlace(app, 'coffee', { y: 0.3, height: 0.2 });
			let { saved } = await openPlacement(page, 'coffee');
			const band = () => page.locator(`${MODAL} .placement .band`).boundingBox();
			await pinch(page, await band(), 30, 90);
			assert.equal(Number((2 ** (await slider(page, 'size'))).toFixed(2)), 3, 'three times the size');
			assert.equal(await page.locator(SLIDER('width')).count(), 0, 'its shape kept');
			await page.locator(`${MODAL} .placement .band[data-drawn]`).waitFor();
			const tall = await page.locator(`${MODAL} .band g.field[data-field="coffee"] .point-fg`).last().evaluate((d) => d.getBoundingClientRect().height);
			assert.ok(Math.abs(tall - 3 * D) < 1, `the dot drawn ${tall}px, three times ${D}`);
			await done(page, saved);
			const dot = await spec(app, 'coffee');
			assert.deepEqual([dot.symbol_scale, dot.symbol_aspect, dot.y, dot.height], [3, undefined, 0.3, 0.2], 'kept as it lifted; the lane where it was');

			await app.run(['track', 'work', '--verb', 'start']);
			await setPlace(app, 'work', { y: 0.3, height: 0.2 });
			({ saved } = await openPlacement(page, 'work'));
			await pinch(page, await band(), 60, 30);
			await done(page, saved);
			const bar = await spec(app, 'work');
			assert.deepEqual([bar.y, bar.height], [0.35, 0.1], 'half as tall about its middle');
		});
	});

	// da-srrqd, vividn, 2026-10-22: «They should actually be inside the placement configuration tool, so that
	// you can see the dots/states/bars and what they look like as real data as you're aligning it».
	test('a field with nothing today is drawn as samples in its lane, as the form holds it; one with entries today, as those', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.run(['track', 'mood', '--verb', 'switch', '--states', 'happy,sad']);
			await setPlace(app, 'mood', { y: 0.3, height: 0.2 });
			const blocks = page.locator(`${MODAL} .band g.field[data-field="mood"] rect.block`);
			const states = () => blocks.evaluateAll((all) => [...new Set(all.map((b) => b.dataset.state))].sort());
			const until = (what, test, arg = null) =>
				page.waitForFunction(test, arg, { timeout: 5000 }).catch(() => assert.fail(`never: ${what}`));

			let { saved } = await openPlacement(page, 'mood');
			assert.deepEqual(await states(), ['happy', 'sad'], 'its states, taking turns');
			await tap(page, 'mood');
			const lane = await page.locator(BOX).boundingBox();
			const drawn = async () => {
				const all = await blocks.evaluateAll((els) => els.map((b) => b.getBoundingClientRect()).map((r) => [r.top, r.bottom]));
				return [Math.min(...all.map((r) => r[0])), Math.max(...all.map((r) => r[1]))];
			};
			const [top, bottom] = await drawn();
			assert.ok(Math.abs(top - lane.y) < 1.5 && Math.abs(bottom - lane.y - lane.height) < 1.5, `${[top, bottom]} in ${lane.y}+${lane.height}`);

			// A state's colour is drawn as the form changes it, before any save.
			const happy = page.locator(`${MODAL} .state`).nth(0);
			assert.equal((await happy.locator('.name').innerText()).trim(), 'happy');
			await happy.locator('.swatch[aria-expanded]').click();
			const pick = happy.locator('.set .swatch').nth(3);
			const color = await pick.getAttribute('data-color');
			await pick.click();
			await until(
				`happy drawn in ${color}`,
				(color) => {
					const all = [...document.querySelectorAll('.placement .band rect.block[data-state="happy"]')];
					return all.length > 0 && all.every((b) => b.getAttribute('fill') === color);
				},
				color
			);
			// Moved, the samples are drawn again in the lane where it is let go.
			await page.locator(`${MODAL} .placement .band`).evaluate((el) => el.scrollIntoView({ block: 'center' }));
			await drag(page, 'mood', 0.2 * H);
			await until('the samples drawn again where the lane was let go', () => {
				const svg = document.querySelector('.placement .band svg');
				const ys = [...svg.querySelectorAll('g.field[data-field="mood"] rect.block')].map((b) => Number(b.getAttribute('y')));
				const at = document.querySelector('.placement .box').getBoundingClientRect().top - svg.getBoundingClientRect().top;
				return ys.length > 0 && Math.abs(Math.min(...ys) - at) < 1.5 && Math.abs(at - 55) < 1.5;
			});
			await leaveField(page);
			assert.equal(await saved, null);
			assert.equal((await app.run(['tail', 'mood', '--json'])).stdout.includes('"happy"'), false, 'no sample was written');

			// With an entry in the last six hours, that is what «6 hours» draws: one stretch of happy, no sample.
			await app.run(['switch', 'mood', 'happy', '-t', '-30']);
			({ saved } = await openPlacement(page, 'mood'));
			await turn(page, '6 hours');
			assert.deepEqual([await blocks.count(), await states()], [1, ['happy']]);
			await leaveField(page);
			assert.equal(await saved, null);
		});
	});

	// da-jc8ic, vividn, 2026-10-26: «default should be to show no contextual data, just a sample of the field being
	// set … Clicking it changes [now], which then shows current now state of everything … another click -> [12 hours]
	// which shows all the data from the last 12 hours (no errors showed here though please). If any occurences of the
	// field actually happen in the last 12 hours, actually use these to do the placement».
	// da-y72v8, vividn, 2026-10-28: «change "now" on the context button to be "current" so that the button stays the same
	// size across modes, let's change 12 hours to be 6 hours».
	test('the context button cycles context, current and 6 hours: the sample alone, every state now, the last six hours', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.run(['switch', 'mood', 'happy', '-t', '-300']);
			await app.run(['start', 'work', '-t', '-120']);
			await app.run(['occur', 'coffee', '-t', '-60']);
			// A close with no open, which `check integrity` flags and today's dayview marks.
			await app.run(['end', 'lamp', '-t', '-30']);
			assert.match((await app.run(['dayview'])).stdout, /integrity-error/);
			await app.run(['track', 'pill', '--verb', 'occur']);
			await app.run(['track', 'light', '--verb', 'start']);
			await app.run(['track', 'weather', '--verb', 'switch', '--states', 'sun,rain']);

			/** What the band draws: each field's marks, their states, whether they name an entry, and its integrity marks. */
			const picture = (field) =>
				page.locator(`${MODAL} .placement .band svg`).evaluate((svg, field) => {
					const width = svg.getBoundingClientRect().width;
					const groups = [...svg.querySelectorAll('g.field')];
					return {
						fields: groups.map((g) => g.dataset.field).sort(),
						others: Object.fromEntries(
							groups
								.filter((g) => g.dataset.field !== field)
								.map((g) => [
									g.dataset.field,
									[...g.querySelectorAll('rect.block')].map((b) => Math.round(b.getBoundingClientRect().width - width))
								])
						),
						own: svg.querySelectorAll(`g.field[data-field="${field}"] :is(rect.block, .point-fg)`).length,
						named: svg.querySelectorAll(`g.field[data-field="${field}"] [data-id]`).length,
						real: svg.querySelector(`g.field[data-field="${field}"]`)?.classList.contains('real'),
						errors: svg.querySelectorAll('.integrity-error').length
					};
				}, field);

			for (const field of ['pill', 'light', 'weather']) {
				const { saved } = await openPlacement(page, field);
				const around = page.locator(`${MODAL} .placement button.around`);
				assert.equal((await around.innerText()).trim(), 'context', `${field} opens on context`);
				let seen = await picture(field);
				assert.deepEqual([seen.fields, seen.errors, seen.named], [[field], 0, 0], `${field}: the sample alone`);
				assert.ok(seen.own > 1, `${field}: a sample, ${seen.own} marks`);

				await turn(page, 'current');
				seen = await picture(field);
				// One state a field, each across the whole band; coffee's dot is no state.
				assert.deepEqual(seen.others, { mood: [0], work: [0] }, `${field}: every state now`);
				assert.ok(seen.own > 1 && seen.named === 0, `${field}: the sample over them`);

				await turn(page, '6 hours');
				seen = await picture(field);
				assert.deepEqual(seen.fields, ['coffee', field, 'mood', 'work'].sort(), `${field}: the last six hours`);
				assert.equal(seen.errors, 0, `${field}: no integrity marks`);
				assert.deepEqual([seen.own > 1, seen.named, seen.real], [true, 0, false], `${field}: none of its own, so the sample`);

				await turn(page, 'context');
				assert.deepEqual((await picture(field)).fields, [field], `${field}: back to the sample alone`);
				await leaveField(page);
				assert.equal(await saved, null);
			}

			// With an entry in the last six hours, that entry is what is placed.
			await app.run(['occur', 'pill', '-t', '-90']);
			const { saved } = await openPlacement(page, 'pill');
			assert.equal((await picture('pill')).named, 0, 'context: still the sample');
			await turn(page, '6 hours');
			const seen = await picture('pill');
			assert.deepEqual([seen.own, seen.named, seen.real], [1, 1, true], 'its own dot, outlined');
			// A drag on that real dot moves the lane, and the dot with it.
			const [, before] = await middle(page, 'pill');
			await drag(page, 'pill', 16);
			await page.waitForFunction(
				([sel, y]) => {
					const r = document.querySelector(sel)?.getBoundingClientRect();
					return r && Math.abs(r.y + r.height / 2 - y) < 1;
				},
				[marks('pill'), before + 16]
			);
			await done(page, saved);
			assert.notEqual((await spec(app, 'pill')).y, undefined, 'the lane it was dragged to');
		});
	});

	// da-sbxz1, vividn, 2026-10-28: «the context/eye button on the placement section doesn't seem to do anything».
	// A new field not yet named drew today's day with no sample, which no context is drawn around. da-y72v8, vividn,
	// 2026-10-28: «when field is empty do not show anything in the placement tool (can render context, but should not
	// have any sample data yet)».
	test('each click of the context button changes what the band draws, on a field with entries and on a new one', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.run(['switch', 'mood', 'happy', '-t', '-300']);
			await app.run(['start', 'work', '-t', '-120']);
			for (const t of ['-900', '-60', '-20']) await app.run(['occur', 'coffee', '-t', t]);

			/** What the band was drawn around, and each field's marks in it. */
			const picture = () =>
				page.locator(`${MODAL} .placement .band svg`).evaluate((svg) => ({
					context: svg.dataset.context,
					marks: [...svg.querySelectorAll('g.field')].map((g) => `${g.dataset.field}:${g.querySelectorAll('rect.block, .point-fg').length}`).sort()
				}));

			// The new one named, as a field is before its shapes show (da-4ta1k).
			for (const [field, verb] of [['coffee'], ['fresh', 'occur']]) {
				const { saved } = await (verb ? openField(page, field, verb) : openPlacement(page, field));
				await page.locator(`${MODAL} .placement .band[data-drawn] svg`).waitFor();
				let last = await picture();
				assert.equal(last.context, 'none', `«${field}» opens on context`);
				for (const [label, context] of [['current', 'now'], ['6 hours', '6h'], ['context', 'none']]) {
					await turn(page, label);
					const seen = await picture();
					assert.equal(seen.context, context);
					assert.notDeepEqual(seen.marks, last.marks, `«${field}», ${label}: the band changed`);
					last = seen;
				}
				assert.deepEqual(last.marks, [`${field}:8`], `«${field}»: the sample alone`);
				await leaveField(page);
				assert.equal(await saved, null);
			}
		});
	});

	// da-y72v8, vividn, 2026-10-28: «make the placement widget about 2/3 of it's current height / move the now line
	// always to the right edge of the placement widget».
	test('the band is two thirds as tall, now at its right edge in every context, and the context button one width in each, its icon centred down it', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.run(['switch', 'mood', 'happy', '-t', '-300']);
			await app.run(['track', 'pill', '--verb', 'occur']);
			for (const [field, verb] of [['pill'], ['', 'occur']]) {
				const { saved } = await (field ? openPlacement(page, field) : openField(page, 'fresh', verb));
				await page.locator(`${MODAL} .placement .band[data-drawn] svg`).waitFor();
				const widths = [];
				for (const label of ['context', 'current', '6 hours']) {
					await turn(page, label);
					const at = await page.locator(`${MODAL} .placement .band svg`).evaluate((svg) => {
						const r = svg.getBoundingClientRect();
						const now = svg.querySelector('line.current-time-line')?.getBoundingClientRect();
						return { height: r.height, right: r.right, now: now && (now.left + now.right) / 2 };
					});
					assert.equal(at.height, H, `«${field}», ${label}: the band's height`);
					assert.ok(at.now !== undefined && Math.abs(at.now - at.right) < 1.5, `«${field}», ${label}: now at ${at.now}, the edge at ${at.right}`);
					widths.push(Math.round((await page.locator(`${MODAL} .placement button.around`).boundingBox()).width));
					// da-t038c, vividn, 2026-11-05: «on the context button, vertically center the layers icon at all three levels».
					const [icon, button] = await page.locator(`${MODAL} .placement button.around`).evaluate((b) => {
						const ink = [...b.querySelectorAll('svg path')].map((p) => p.getBoundingClientRect());
						const r = b.getBoundingClientRect();
						return [(Math.min(...ink.map((i) => i.top)) + Math.max(...ink.map((i) => i.bottom))) / 2, r.top + r.height / 2];
					});
					assert.ok(Math.abs(icon - button) <= 1, `«${field}», ${label}: the icon's middle at ${icon}, the button's at ${button}`);
				}
				assert.equal(new Set(widths).size, 1, `the context button's widths: ${widths}`);
				await leaveField(page);
				assert.equal(await saved, null);
			}
		});
	});

	// da-woyqh, vividn, 2026-10-30: «the placement widget should allow completely hiding».
	describe('the eye', () => {
		/** The eye, beside the color and the symbol since da-rmzxy. */
		const EYE = `${MODAL} .row:has(.label.near) button.eye`;
		/** The fields each picture draws, as the CLI says. */
		const pictures = async (app) => {
			const day = JSON.parse((await app.run(['dayview', '--show', 'json'])).stdout);
			const now = JSON.parse((await app.run(['nowview', '--show', 'json'])).stdout);
			return {
				dayview: day.days.flatMap((d) => d.fields.map((f) => f.field)).sort(),
				nowview: now.panel.map((f) => f.field).sort()
			};
		};
		const onBand = (page, field) => page.locator(`${MODAL} .placement .band g.field[data-field="${field}"]`);

		test('closed, a field is on neither picture and still logs; open, it is drawn again', async () => {
			await shared.solo(async (app) => {
				const { page } = app;
				await app.run(['start', 'walk', '-t', '-30']);
				await app.run(['start', 'read', '-t', '-20']);

				let { saved } = await openPlacement(page, 'walk');
				assert.equal(await page.locator(EYE).getAttribute('aria-pressed'), 'false', 'open');
				assert.equal(await page.locator(`${EYE} circle`).count(), 1, 'an open eye has a pupil');
				// vividn, 2026-12-06: «put "visible", change it to "hidden" when the eye is closed» (da-rmzxy).
				assert.equal((await page.locator(EYE).innerText()).trim(), 'visible');
				await onBand(page, 'walk').waitFor();
				await tap(page, 'walk');
				await page.locator(EYE).click();
				assert.equal(await page.locator(EYE).getAttribute('aria-pressed'), 'true', 'closed');
				assert.equal(await page.locator(BOX).count(), 0, 'no box left round marks no longer drawn');
				assert.equal(await page.locator(`${EYE} circle`).count(), 0, 'a closed eye has none');
				assert.equal((await page.locator(EYE).innerText()).trim(), 'hidden');
				await onBand(page, 'walk').waitFor({ state: 'detached' });
				await leaveField(page);
				await saved;

				assert.equal((await spec(app, 'walk')).render, false);
				assert.deepEqual(await pictures(app), { dayview: ['read'], nowview: ['read'] });
				assert.match((await app.run(['tail', 'walk'])).stdout, /walk/, 'still in the tail');
				assert.ok(await lane(app, 'walk'), 'still in the fields widget');

				await app.pressWidget('walk', 'end');
				assert.equal(JSON.parse((await app.run(['tail', 'walk', '--json'])).stdout).rows.length, 2, 'a tap still logs it');
				assert.deepEqual((await pictures(app)).dayview, ['read'], 'and it stays hidden');

				({ saved } = await openPlacement(page, 'walk'));
				assert.equal(await page.locator(EYE).getAttribute('aria-pressed'), 'true', 'opens as it was saved');
				await page.locator(EYE).click();
				await onBand(page, 'walk').waitFor();
				await leaveField(page);
				await saved;
				assert.equal('render' in (await spec(app, 'walk')), false, 'open is no key at all');
				assert.deepEqual((await pictures(app)).dayview, ['read', 'walk']);
			});
		});

		test('a hidden lane gives its room back: nothing is drawn or named there, and no other lane moves', async () => {
			await onSeam(async (app) => {
				const { page } = app;
				for (const f of ['over', 'under']) await app.run(['start', f, '-t', '-30']);
				await setPlace(app, 'over', { y: 0.2, height: 0.4, z_index: 2, anchorable: true });
				await setPlace(app, 'under', { y: 0.3, height: 0.2, z_index: 1 });
				await app.run(['start', 'tied', '-t', '-30']);
				await setPlace(app, 'tied', { relative_to: 'over', anchor_pos_ratio: 0.5, anchor_size_ratio: 0.5 });
				const before = [await lane(app, 'under'), await lane(app, 'tied')].map((f) => [f.y, f.height]);

				/** What is on top at the middle of `under`'s first block, and the names the band prints, on `under`'s band with every state now. */
				const look = async () => {
					const opened = await openPlacement(page, 'under');
					await turn(page, 'current');
					await page.locator(`${MODAL} .placement .band[data-drawn]`).waitFor();
					const seen = await page.locator(`${MODAL} .placement .band`).evaluate((band) => {
						const svg = band.querySelector('svg');
						const r = svg.querySelector('g.field[data-field="under"] rect.block').getBoundingClientRect();
						const top = document.elementsFromPoint(r.x + r.width / 2, r.y + r.height / 2).find((el) => svg.contains(el) && el.closest('g.field'));
						return { top: top.closest('g.field').dataset.field, names: [...band.querySelectorAll('.name')].map((n) => n.textContent) };
					});
					await leaveField(page);
					await opened.saved;
					return seen;
				};
				const drawn = await look();
				assert.equal(drawn.top, 'over', 'its lane lies over this one, until');
				assert.ok(drawn.names.includes('over'), drawn.names.join());
				await setPlace(app, 'over', { render: false });
				const seen = await look();
				assert.equal(seen.top, 'under', 'nothing lies over it');
				assert.equal(seen.names.includes('over'), false, seen.names.join());
				assert.deepEqual([await lane(app, 'under'), await lane(app, 'tied')].map((f) => [f.y, f.height]), before, 'and it stayed where it was, its anchor hidden or not');
			});
		});

		// da-g1nae, vividn, 2026-11-11: «also remove the "hidden: <hidden fields>" that appears below every placement tool, this is not the place to show this».
		test('the tool names no other field hidden: a hidden field is shown again from its own setup', async () => {
			await onSeam(async (app) => {
				const { page } = app;
				for (const f of ['walk', 'read', 'cook']) await app.run(['start', f, '-t', '-30']);
				await setPlace(app, 'walk', { render: false });
				await setPlace(app, 'cook', { render: false });

				await openPlacement(page, 'read');
				await turn(page, 'current');
				await page.locator(`${MODAL} .placement .band[data-drawn]`).waitFor();
				const words = await page.locator(`${MODAL} .placement`).innerText();
				assert.doesNotMatch(words, /hidden/i, words);
				assert.equal(await page.locator(`${MODAL} button.eye`).count(), 1, 'one eye, the field\'s own');
				assert.equal(await page.locator(`${MODAL} .placement`).getByRole('button', { name: /walk|cook/ }).count(), 0, 'nothing names a hidden field');
				await leaveField(page);
			});
		});

		test('anchoring a hidden field leaves it hidden', async () => {
			await onSeam(async (app) => {
				const { page } = app;
				for (const f of ['body', 'walk']) await app.run(['start', f, '-t', '-30']);
				await setPlace(app, 'body', { y: 0.2, height: 0.4, anchorable: true });
				await setPlace(app, 'walk', { render: false });
				const { saved } = await openPlacement(page, 'walk');
				await page.selectOption(PICKER, 'body');
				await leaveField(page);
				await saved;
				const after = await spec(app, 'walk');
				assert.deepEqual([after.relative_to, after.render], ['body', false]);
			});
		});

		test("a field under a template that hides is drawn by its own eye, the template's key showing through otherwise", async () => {
			await onSeam(async (app) => {
				const { page } = app;
				await app.run(['setup', 'job__%hid:8%', '--verb', 'occur']);
				await app.run(['setup', 'job__%hid:8%', '--from-json', JSON.stringify({ ...(await spec(app, 'job__%hid:8%')), render: false })]);
				await app.run(['occur', 'job__abcd1234', '-t', '-5']);
				const { saved } = await openPlacement(page, 'job__abcd1234');
				assert.equal(await page.locator(EYE).getAttribute('aria-pressed'), 'true', 'the template hides it');
				await page.locator(EYE).click();
				await leaveField(page);
				await saved;
				assert.equal((await spec(app, 'job__abcd1234')).render, true);
				assert.deepEqual((await pictures(app)).dayview, ['job__abcd1234']);
			});
		});
	});

	// da-u3sq2, vividn, 2026-11-05: «switching a field to be an on/off; changing the size, and then switching back
	// to a moment prevents you from resizing or changing the positioning of the occur dot». The bar's height stayed
	// the lane's, and a moment's dot, drawn at the lane's centre whatever its height, was moved as that tall lane:
	// held inside the day by an edge nobody could see, a lane of 0.92 left the dot 0.08 of the day to move in.
	test('a moment taken to on/off, its bar made tall, and back to moment: its dot sizes, and moves across the whole day', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			const D = 0.08 * H;
			await app.run(['track', 'coffee', '--verb', 'occur']);
			await setPlace(app, 'coffee', { y: 0.3, height: 0.2 });
			const { saved } = await openPlacement(page, 'coffee');
			const kind = async (verb) => {
				await page.locator(`${MODAL} button.verb[data-verb="${verb}"]`).click();
				await page.locator(`${MODAL} .placement .band[data-drawn] svg`).waitFor();
			};
			await kind('start');
			await tap(page, 'coffee');
			await pull(page, await handle(page, 'top'), 0, -H);
			await pull(page, await handle(page, 'bottom'), 0, H);
			assert.deepEqual([await slider(page, 'y'), await slider(page, 'size')], [0.5, 1], 'the bar the whole day');
			await kind('occur');

			await tap(page, 'coffee');
			assert.equal(await page.locator(`${BOX}.dot`).count(), 1, 'the box is the dot');
			const dot = () =>
				page.evaluate(() => {
					const r = [...document.querySelectorAll('.placement .band g.field[data-field="coffee"] .point-fg')].at(-1).getBoundingClientRect();
					return { y: r.y + r.height / 2, h: r.height };
				});
			await pull(page, await handle(page, '0,1'), 0, 8);
			assert.ok(Math.abs((await dot()).h - (D + 16)) < 1, `the bottom edge sizes it: ${(await dot()).h} vs ${D + 16}`);
			for (const dy of [-0.3 * H, 0.4 * H]) {
				const before = (await dot()).y;
				await drag(page, 'coffee', dy);
				await page.locator(`${MODAL} .placement .band[data-drawn]`).waitFor();
				assert.ok(Math.abs((await dot()).y - (before + dy)) < 1, `a drag of ${dy}px moves it so: ${(await dot()).y - before}`);
			}
			await done(page, saved);
			const shown = await spec(app, 'coffee');
			assert.equal(shown.verb, 'occur');
			assert.ok(Math.abs(shown.y + shown.height / 2 - 0.6) < 0.01, `its centre where it was dropped: ${shown.y} + ${shown.height} / 2`);
			assert.ok(shown.y >= 0 && shown.y + shown.height <= 1, `the lane inside the day: ${shown.y}, ${shown.height}`);
			assert.ok(Math.abs(shown.symbol_scale - (D + 16) / D) < 0.01, `scale ${shown.symbol_scale}`);
		});
	});

	// da-rmzxy, vividn, 2026-12-06: «beneath this row put a "size" slider that changes the dot or bars size» / «on
	// the left side of the placement widget, put a vertical slider that lets you adjust the y placement».
	test("a bar's size and y sliders write what a drag writes, and a drag moves them; the reset puts back both", async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.run(['track', 'work', '--verb', 'start']);
			await setPlace(app, 'work', { y: 0.3, height: 0.2 });
			await app.run(['start', 'work', '-t', '-30']);
			let { saved } = await openPlacement(page, 'work');
			assert.deepEqual([await slider(page, 'y'), await slider(page, 'size')], [0.4, 0.2], 'its centre and its height');
			await slide(page, 'size', 0.1);
			await slide(page, 'y', 0.7);
			await done(page, saved);
			let shown = await spec(app, 'work');
			assert.deepEqual([shown.y, shown.height], [0.65, 0.1], 'half as tall about its middle, then its centre at 0.7');

			({ saved } = await openPlacement(page, 'work'));
			await drag(page, 'work', -0.2 * H);
			assert.ok(Math.abs((await slider(page, 'y')) - 0.5) < 0.002, 'a drag moves the y slider');
			await tap(page, 'work');
			await pull(page, await handle(page, 'bottom'), 0, 0.1 * H);
			assert.ok(Math.abs((await slider(page, 'size')) - 0.2) < 0.002, 'an edge moves the size slider');
			await done(page, saved);
			shown = await spec(app, 'work');
			assert.deepEqual([shown.y, shown.height], [0.45, 0.2]);

			({ saved } = await openPlacement(page, 'work'));
			await page.locator(LANE_RESET).click();
			await done(page, saved);
			shown = await spec(app, 'work');
			assert.deepEqual([shown.y, shown.height], [undefined, undefined], 'back to the lane its name gives');
		});
	});

	// da-rmzxy, vividn, 2026-12-06, 16:55: «to the right next to the new size slider, for moment dots, move the lock apsect
	// ratio button ... When aspect ratio is unlocked animate a second slider sliding out beneath the first one ...
	// "1:1", which resets the second slider to be equal to the first ... If the two aspects are 1:1, then remove the
	// second slider».
	test("a dot's size slider writes its scale; unlocked, a width slider writes its aspect, kept out while it is not round", async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.run(['track', 'pill', '--verb', 'occur']);
			await setPlace(app, 'pill', { y: 0.3, height: 0.2 });
			let { saved } = await openPlacement(page, 'pill');
			const lock = page.locator(`${MODAL} .placement button[aria-label="lock the dot's aspect"]`);
			const width = page.locator(SLIDER('width'));
			// The lock stands right of the size slider, on its line.
			assert.equal(await page.locator(`${MODAL} .placement .row:has(input.size) input.size ~ button[aria-label="lock the dot's aspect"]`).count(), 1);

			await slide(page, 'size', 1);
			assert.equal(await width.count(), 0, 'locked and round: one slider');
			await lock.click();
			await width.waitFor();
			assert.equal(2 ** (await slider(page, 'width')), 2, 'the width slider reads the width, twice the standard');
			await slide(page, 'width', 2);
			await slide(page, 'size', 0);
			// Unlocked, each side alone: four wide, one tall.
			await lock.click();
			assert.equal(await width.count(), 1, 'locked, not round: still out');
			await slide(page, 'size', 1);
			assert.equal(2 ** (await slider(page, 'width')), 8, 'locked, the width scales with the size');
			await done(page, saved);
			let shown = await spec(app, 'pill');
			assert.deepEqual([shown.symbol_scale, shown.symbol_aspect, shown.y, shown.height], [2, 4, 0.3, 0.2], 'the scale and the aspect, the lane left');

			({ saved } = await openPlacement(page, 'pill'));
			await lock.click();
			await page.locator(`${MODAL} .placement .row:has(input.width) button`, { hasText: '1:1' }).click();
			assert.equal(await width.count(), 1, 'unlocked: out though round');
			await lock.click();
			await width.waitFor({ state: 'detached' });
			// A drag of the dot's bottom edge moves the size slider.
			await tap(page, 'pill');
			const before = await slider(page, 'size');
			await pull(page, await handle(page, '0,1'), 0, 8);
			assert.ok((await slider(page, 'size')) > before, 'the handle moves the size slider');
			await done(page, saved);
			shown = await spec(app, 'pill');
			assert.equal('symbol_aspect' in shown, false, 'round again');
		});
	});

	// da_4w6296ma: read in the slider's own task, before the CLI draws it at that size. WebKit's leg threw the glyphs off.
	for (const { name, options, skip } of SHAPES)
		test(`${name}: a glyph sized by the slider stays where it stands`, { skip }, async () => {
			await withApp(async (app) => {
				const { page } = app;
				await app.run(['setup', 'cup', '--verb', 'occur', '--symbol', '☕']);
				await openPlacement(page, 'cup');
				await page.locator(marks('cup')).first().waitFor();
				await app.idle();
				const [rest, sized] = await page.locator(`${MODAL} .placement`).evaluate(async (el) => {
					const read = () =>
						[...el.querySelectorAll('g.field[data-field="cup"] text.point-fg')].map((t) => {
							const r = t.getBoundingClientRect();
							return { x: r.x + r.width / 2, w: r.width };
						});
					const rest = read();
					const size = el.querySelector('input.size');
					size.value = Number(size.value) + 1;
					size.dispatchEvent(new Event('input', { bubbles: true }));
					await new Promise((done) => setTimeout(done, 0));
					return [rest, read()];
				});
				assert.ok(rest.length > 1 && sized.length === rest.length, `${rest.length} glyphs, then ${sized.length}`);
				rest.forEach((g, i) => {
					assert.ok(Math.abs(sized[i].w / g.w - 2) < 0.1, `the glyph is ${sized[i].w}px wide, was ${g.w}`);
					assert.ok(Math.abs(sized[i].x - g.x) < 1, `the glyph is at ${sized[i].x}, was at ${g.x}`);
				});
				assert.deepEqual(app.errors, []);
			}, options);
		});

	// da-rmzxy: «remove the 1.00x1.00 text entirely, same with the y and h text» / «remove the field label on the right
	// hand side» / «move the context button to the lower right coner under the placement widget» / «add a little
	// "example data: how your data will be displayed" in the lower right hand corner».
	test('the band prints no numbers and names no field of its own; the context button and the caption stand under it, at its right', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.run(['track', 'pill', '--verb', 'occur']);
			const { saved } = await openPlacement(page, 'pill');
			const words = await page.locator(`${MODAL} .placement`).innerText();
			assert.doesNotMatch(words, /\d\.\d\d/, 'no readout');
			assert.equal(await page.locator(`${MODAL} .placement .band span`).evaluateAll((all) => all.filter((s) => s.textContent === 'pill').length), 0, 'no label of its own');
			const band = await page.locator(`${MODAL} .placement .band`).boundingBox();
			const around = await page.locator(`${MODAL} .placement button.around`).boundingBox();
			const caption = await page.locator(`${MODAL} .placement .caption`).boundingBox();
			assert.ok(around.y >= band.y + band.height, 'the context button under the band');
			assert.ok(Math.abs(around.x + around.width - (band.x + band.width)) < 1.5, 'at its right');
			assert.ok(caption.x + caption.width <= around.x && Math.abs(caption.y + caption.height / 2 - (around.y + around.height / 2)) < 2, 'the caption just left of it');
			// The reset in the corner outside the band: left of the size slider, over the y slider.
			const [reset, size, y] = await Promise.all([LANE_RESET, SLIDER('size'), SLIDER('y')].map((sel) => page.locator(sel).boundingBox()));
			assert.ok(reset.x + reset.width <= size.x && reset.y + reset.height <= y.y && reset.x + reset.width <= band.x, 'left of the size slider, above the y slider');
			assert.ok(y.x + y.width <= band.x, 'the y slider at the band\'s left');
			await leaveField(page);
			assert.equal(await saved, null);
		});
	});

	// da-bgs3a: on a 390px phone the button wrapped to the line's start, under the caption. vividn, 2026-12-06: «move
	// the context button to the lower right coner under the placement widget». An on/off field's «be anchor» shares
	// the line, a moment's does not.
	test('at 390px the context button stays at the band\'s lower right, the caption beside it or wrapped above it at the right', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			const was = page.viewportSize();
			await page.setViewportSize({ width: 390, height: was.height });
			try {
				await app.run(['track', 'pill', '--verb', 'occur']);
				await app.run(['track', 'coffee', '--verb', 'start']);
				for (const field of ['pill', 'coffee']) {
					const { saved } = await openPlacement(page, field);
					const band = await page.locator(`${MODAL} .placement .band`).boundingBox();
					const around = await page.locator(`${MODAL} .placement button.around`).boundingBox();
					const caption = await page.locator(`${MODAL} .placement .caption`).boundingBox();
					assert.ok(around.y >= band.y + band.height, `${field}: the context button under the band`);
					assert.ok(Math.abs(around.x + around.width - (band.x + band.width)) < 1.5, `${field}: at its right`);
					const beside = caption.x + caption.width <= around.x && Math.abs(caption.y + caption.height / 2 - (around.y + around.height / 2)) < 2;
					const above = caption.y + caption.height <= around.y && Math.abs(caption.x + caption.width - (around.x + around.width)) < 1.5;
					assert.ok(beside || above, `${field}: the caption just left of it, or above it at the right`);
					await leaveField(page);
					assert.equal(await saved, null);
				}
			} finally {
				await page.setViewportSize(was);
			}
		});
	});
});
