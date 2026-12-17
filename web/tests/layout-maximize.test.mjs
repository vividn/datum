// One pane, filling the page — the maximize badge (da-00am).
//
// vividn, on the deployed build: «Next to the + icon on the pane frame,
// let's add a little maximize icon, that then maximizes the pane, leaving
// the layout and coming back should unmaximize the pane, the maximize
// shouldn't be too sticky in general.»
//
// So there are two halves to hold the app to, and both are here. The first
// is that maximizing SHOWS the pane alone, filling the root's content —
// including a pane drawn inside a nested layout, which fills the page and
// not the box it was in, because a maximize into a small box is not one.
//
// The second is that it is VIEW STATE and nothing else
// (`#lib/layout/maximize.ts`): the tree is not touched, so no draft is
// written, no layout wears the modified dot, the ratios come back exactly,
// and the state is gone on a reload, on leaving the layout and coming back,
// and whenever the pane it names is no longer there. That is what «not too
// sticky» means, and it is the half a reader would only notice by losing
// their layout to it.
//
// Driven through the built app in a real browser, like the other `layout-*`
// files, and reading what a reader sees: the panes on screen, their boxes,
// the badge's own label.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import {
	DESKTOP,
	MINE,
	PHONE,
	addTab,
	placeBar,
	enterLayoutMode,
	exactly,
	fill,
	leaveLayoutMode,
	manage,
	maximizeButton,
	more,
	moveBar,
	pane,
	rootTab,
	settled,
	titles
} from './support/layout.mjs';

before(startApp);
after(stopApp);

// ONE APP per screen (da-6b3dj, sharedApp in support/app.mjs): `solo` puts
// back a `main` a test edited (`restoreMain`), and the shell's `restore` drops
// any maximize left in force with it. The one that still opens an app of
// its own reloads.
const shared = sharedApp(DESKTOP);
const phone = sharedApp(PHONE);

/** The desktop default (defaults.ts), as the panes are titled. */
const SIX = ['dayview', 'cli', 'nowview', 'tail', 'custom', 'collect'];

/** Maximize or restore `id`, and wait for the page to settle on it — in normal mode, where the badge maximizes. */
async function press(page, id) {
	await leaveLayoutMode(page);
	await maximizeButton(page, id).click();
	await settled(page);
}

/** Every split's ratios, as the tree holds them: what «the tree did not change» reads as. */
const ratios = (page) =>
	page.evaluate(() => JSON.stringify(window.datum.layout.current(), (key, value) => (key === 'ratios' ? value : value)).match(/"ratios":\[[^\]]*\]/g));

/** The `main` layout's draft, as stored — null when nothing has been edited. */
const draftOf = (page) => page.evaluate(() => localStorage.getItem('datum.layout.draft.v1.main'));

/** How many root tabs wear the orange modified dot. */
const dots = (page) => page.locator('.root-bar [role="tab"].modified').count();

const boxOf = async (locator) => {
	const box = await locator.boundingBox();
	assert.ok(box, 'nothing to measure');
	return box;
};

/** Two boxes the same, to within a bar's row — the slack a frame's title has. */
function sameBox(got, want, what) {
	for (const side of ['x', 'y', 'width', 'height'])
		assert.ok(
			Math.abs(got[side] - want[side]) <= 16,
			`${what}: ${side} is ${got[side].toFixed(1)}, not ${want[side].toFixed(1)}`
		);
}

/** Whether a maximize is in force at all, as the badges report it. */
const pressed = (page) => page.locator('button.maximize[aria-pressed="true"]').count();

describe('the maximize badge', () => {
	test('fills the root with the one pane, and puts the tree back exactly', async () => {
		await shared.solo(async ({ page, errors }) => {
			// The box the whole tree has is the box the one pane must take.
			const whole = await boxOf(page.locator('[data-split="main"]'));
			const before = { ratios: await ratios(page), draft: await draftOf(page) };
			assert.deepEqual(await titles(page), SIX);

			await press(page, 'repl');
			assert.deepEqual(await titles(page), ['cli']);
			sameBox(await boxOf(pane(page, 'repl')), whole, 'the maximized cli');

			const badge = maximizeButton(page, 'repl');
			// Its name says which pane; its state, that the pane is maximized.
			assert.match(await badge.getAttribute('aria-label'), /\bcli\b/);
			assert.equal(await badge.getAttribute('aria-pressed'), 'true');

			await press(page, 'repl');
			assert.deepEqual(await titles(page), SIX);
			assert.deepEqual(await ratios(page), before.ratios, 'the ratios moved');
			assert.equal(await draftOf(page), before.draft, 'maximizing wrote a draft');
			assert.equal(await dots(page), 0, 'maximizing marked a layout modified');
			assert.equal(await maximizeButton(page, 'repl').getAttribute('aria-pressed'), 'false');
			assert.deepEqual(errors, []);
		});
	});

	// da-x7xjg: the tree stays mounted under the big pane, every other pane
	// at its own size and hidden, so a restore remounts nothing and asks the
	// CLI nothing of the panes that were never moved.
	test('a restore remounts no pane, and asks the CLI nothing', async () => {
		await withApp(async (app) => {
			const { page } = app;
			const unkept = () => page.evaluate(() => [...document.querySelectorAll('section.pane')].filter((p) => !p.__kept).length);
			await app.idle();
			await page.evaluate(() => document.querySelectorAll('section.pane').forEach((p) => (p.__kept = true)));
			await press(page, 'repl');
			await app.idle();
			assert.equal(await unkept(), 0, 'the maximize mounted a pane');
			const seen = await app.spyOnRunner();
			await press(page, 'repl');
			await app.idle();
			assert.deepEqual(await titles(page), SIX);
			assert.deepEqual((await seen()).map((argv) => argv.join(' ')), [], 'the restore asked the CLI');
			assert.equal(await unkept(), 0, 'the restore mounted a pane again');
			assert.deepEqual(app.errors, []);
		}, DESKTOP);
	});

	// «leaving the layout and coming back should unmaximize the pane».
	test('is dropped by opening another layout and coming back', async () => {
		await shared.solo(async ({ page }) => {
			await press(page, 'repl');
			assert.deepEqual(await titles(page), ['cli']);

			await more(page, 'docs');
			await rootTab(page, 'docs').and(page.locator('[aria-selected="true"]')).waitFor();
			// The bar scrolls to the selected place after it is selected: a click mid-scroll misses main (da_ossteglr).
			await settled(page);

			await rootTab(page, 'main').click();
			// Leaving a place slides, and `main` is in front only once the slide lands (`activate`, shell.ts): two still
			// frames can come first, and the panes read were docs' (da_xwx4qqif).
			await rootTab(page, 'main').and(page.locator('[aria-selected="true"]')).waitFor();
			await settled(page);
			assert.deepEqual(await titles(page), SIX);
			assert.equal(await pressed(page), 0);
		});
	});

	test('is gone after a reload', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await press(page, 'repl');
			assert.deepEqual(await titles(page), ['cli']);

			await app.reload();
			await settled(page);
			assert.deepEqual(await titles(page), SIX);
			assert.equal(await pressed(page), 0);
			assert.deepEqual(app.errors, []);
		}, DESKTOP);
	});

	// The healing: the state names a pane, and a pane that is not in the
	// tab's tree any more is simply not honoured. Nothing has to notice.
	test('heals when the maximized pane is closed', async () => {
		await shared.solo(async ({ page, errors }) => {
			await press(page, 'repl');
			await manage(page, 'repl', 'Close pane');
			await settled(page);
			assert.deepEqual(
				await titles(page),
				SIX.filter((t) => t !== 'cli')
			);
			assert.equal(await pressed(page), 0);
			assert.deepEqual(errors, []);
		});
	});

	// A maximize into a small box is not a maximize: a pane drawn inside a
	// nested layout tab fills the ROOT, not the layout that holds it.
	test('a pane inside a nested layout fills the root, not the nested box', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			const whole = await boxOf(page.locator('[data-split="main"]'));
			await page.evaluate((mine) => window.datum.layouts.saveLayout(mine), MINE);
			await manage(page, 'tail', 'split: a new pane to the right');
			await fill(page, 'mine');
			await pane(page, 'm-a').waitFor();
			await settled(page);

			const inner = await boxOf(pane(page, 'm-a'));
			assert.ok(inner.width < whole.width / 2, `the nested pane is already ${inner.width}px wide`);

			await press(page, 'm-a');
			assert.deepEqual(await titles(page), ['nowview']);
			sameBox(await boxOf(pane(page, 'm-a')), whole, "the nested layout's maximized pane");
			assert.deepEqual(app.errors, []);
		});
	});

	// da-961be: a maximize hid the root's content with `visibility`, which
	// every element in the layout inherits, so a maximize and a restore each
	// restyled the whole of it. What it hides now is the box beside each box
	// on the big pane's way up, clipped, `aria-hidden` and refusing focus, and
	// nothing in the layout inherits otherwise. A nested layout's pane, so
	// the frames that hold it are hidden too.
	test('hides all but the big pane, and changes nothing any element of the layout inherits (da-961be)', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await page.evaluate((mine) => window.datum.layouts.saveLayout(mine), MINE);
			await manage(page, 'tail', 'split: a new pane to the right');
			await fill(page, 'mine');
			await pane(page, 'm-a').waitFor();
			await leaveLayoutMode(page);
			await settled(page);
			const front = page.locator('section.root > .content > .tab-body:not(.behind)');
			// What each element inherits, against what it inherited when the
			// layout was whole: by element, since the badge draws another glyph.
			const changed = () =>
				front.evaluate((el) =>
					[...el.querySelectorAll('*')]
						.map((d) => {
							const style = getComputedStyle(d);
							const now = `${style.visibility} ${style.pointerEvents} ${d.closest('[inert]') !== null}`;
							d.__was ??= now;
							return d.__was === now
								? null
								: `${d.tagName}.${d.getAttribute('class')} «${d.textContent?.slice(0, 12)}» in ${d.closest('section[data-pane]')?.dataset.pane}: ${d.__was} → ${now}`;
						})
						.filter(Boolean)
				);
			const muted = () => page.evaluate(() => [...document.querySelectorAll('[aria-hidden="true"]')].map((e) => e.outerHTML.slice(0, 60)));
			assert.deepEqual(await changed(), []);
			const mutedBefore = await muted();

			await press(page, 'm-a');
			assert.deepEqual(await titles(page), ['nowview']);
			const under = await changed();
			assert.deepEqual(under.slice(0, 3), [], `${under.length} elements inherit otherwise under the maximize`);
			// Every control outside the big pane, the nested layout's own bar
			// included, is clipped to nothing and hidden from assistive technology.
			const open = await front.evaluate((el) =>
				[...el.querySelectorAll('button, [tabindex], h2')]
					.filter((c) => !c.closest('section[data-pane="m-a"]') && !c.closest('[inert]'))
					.map((c) => {
						let clipped = false;
						for (let a = c; a && a !== el; a = a.parentElement) clipped ||= getComputedStyle(a).clipPath !== 'none';
						return clipped && c.closest('[aria-hidden="true"]') !== null ? null : c.outerHTML.slice(0, 80);
					})
			);
			assert.ok(open.length > 10, `too few controls outside the big pane to judge: ${open.length}`);
			assert.deepEqual(open.filter(Boolean), [], 'a control outside the big pane is still drawn or read');
			// Wherever the root's box is pressed, the big pane takes it.
			const hits = await page.evaluate(() => {
				const box = document.querySelector('[data-split="main"]').getBoundingClientRect();
				const misses = [];
				for (let i = 1; i < 10; i++)
					for (let j = 1; j < 10; j++) {
						const [x, y] = [box.left + (box.width * i) / 10, box.top + (box.height * j) / 10];
						if (!document.elementFromPoint(x, y)?.closest('section[data-pane="m-a"]')) misses.push(`${Math.round(x)},${Math.round(y)}`);
					}
				return misses;
			});
			assert.deepEqual(hits, [], 'a press in the root went past the big pane');
			// The keyboard passes over what is hidden, and still goes somewhere.
			const stops = [];
			for (const key of [...Array(30).fill('Tab'), ...Array(30).fill('Shift+Tab')]) {
				await page.keyboard.press(key);
				stops.push(
					await page.evaluate(() => {
						const at = document.activeElement;
						if (at?.closest('section[data-pane="m-a"]')) return 'big';
						return at?.closest('[data-split="main"]') ? 'hidden' : (at?.tagName ?? 'none');
					})
				);
			}
			assert.ok(!stops.includes('hidden'), `a key stopped under the maximize: ${stops.join(' ')}`);
			assert.ok(stops.includes('big'), `the keys never reached the big pane: ${stops.join(' ')}`);

			await press(page, 'm-a');
			// `settled` sees the boxes, not datum's answer: until the picture
			// asked at m-a's restored box lands, the one drawn under the
			// maximize is held scaled into it, and `place` hides the axis labels
			// that collide there (da-l3344, 1241px drawn in a 74px box).
			await page.waitForFunction(() => {
				const body = document.querySelector('section[data-pane="m-a"] .body');
				const s = getComputedStyle(body);
				const box = Math.floor(body.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight));
				return body.querySelector('.picture svg.svg')?.width.baseVal.value === box;
			});
			await settled(page);
			assert.ok((await titles(page)).includes('nowview'));
			assert.deepEqual(await changed(), [], 'the layout inherits otherwise after the restore');
			assert.equal(await page.locator('[data-under]').count(), 0, 'the restore left a box hidden');
			assert.deepEqual(await muted(), mutedBefore, 'the restore left a box aria-hidden');
			assert.deepEqual(app.errors, []);
		});
	});

	// Normal mode keeps the LAYOUT from changing (da-vvcxc); maximizing
	// changes nothing saved, so it is the one badge that stays.
	test('normal mode keeps the badge and has no `+` and no `×`', async () => {
		await shared.solo(async ({ page }) => {
			assert.equal(await page.locator('section.pane button.add').count(), 0, 'normal mode has a `+`');
			assert.equal(await page.locator('section.pane button.close').count(), 0, 'normal mode has a `×`');

			await press(page, 'repl');
			assert.deepEqual(await titles(page), ['cli']);
			await press(page, 'repl');
			assert.deepEqual(await titles(page), SIX);
		});
	});

	// Nothing to fill, and no bar to put it on.
	test('the root and a bare holder draw none', async () => {
		await shared.solo(async ({ page }) => {
			const stray = await page.evaluate(() =>
				[...document.querySelectorAll('button.maximize')]
					.map((el) => el.closest('section'))
					.filter((s) => s.classList.contains('root') || s.classList.contains('bare'))
					.map((s) => s.dataset.title)
			);
			assert.deepEqual(stray, []);
			// The badge is on the panes that DO draw a bar, all six of them.
			assert.equal(await page.locator('section.pane > button.maximize').count(), SIX.length);
		});
	});

	// The DOM order is the KEYBOARD's (da-bzhq): the maximize first, then
	// along the bar the tabs and edit mode's buttons (da_vmp1152r), the `×`
	// last, the one destructive badge at the far end from the `+`.
	test('the maximize comes first, the tabs after it, and edit mode\'s buttons last', async () => {
		await shared.solo(async ({ page }) => {
			await enterLayoutMode(page);
			const names = (id) =>
				pane(page, id).evaluate((el) =>
					[el.querySelector(':scope > button.maximize'), ...el.querySelector(':scope > .titlebar > .along').children].map(
						(c) => ['tabs', 'maximize', 'edits'].find((name) => c.classList.contains(name)) ?? c.className
					)
				);
			const edits = (id) => pane(page, id).locator('> .titlebar .edits > *').evaluateAll((els) => els.map((el) => el.getAttribute('aria-label') ?? el.textContent.trim()));
			assert.deepEqual(await names('repl'), ['maximize', 'edits']);
			assert.deepEqual(await edits('repl'), ['Change Widget', 'Split', 'Break out', 'menu of the cli pane', 'add a tab to the cli pane', 'close the cli pane']);
			await addTab(page, 'repl', 'aliases');
			// With several tabs, no `×` (da-k5hu5): the menu's Close tab closes one.
			assert.deepEqual(await names('repl'), ['maximize', 'tabs', 'edits']);
			assert.equal(await pane(page, 'repl').locator('> .titlebar button.close').count(), 0);
		});
	});
});

// THE FRAME WITHOUT A TITLE (da_vmp1152r), vividn's design session,
// 2026-12-11: «we remove the titles of the widget»; the maximize «right now
// it is almost invisible», so it is big, and its hold enters the pane's edit
// mode; and «tapping on a tab name while it is already open could rename it».
describe('the frame without a title', () => {
	test('no pane draws its title in normal mode', async () => {
		await shared.solo(async ({ page }) => {
			assert.equal(await page.locator('section.pane > .titlebar :is(h2, .titlebox)').count(), 0);
			// The cli pane's bar holds the maximize and nothing that reads.
			assert.equal((await pane(page, 'repl').locator('> .titlebar').innerText()).trim(), '');
			assert.equal(await page.locator('section.pane > .titlebar .edits').count(), 0, 'normal mode drew edit buttons');
		});
	});

	// The hold on the maximize, which enters the pane's edit mode, is
	// layout-title.test.mjs's, with that file's real finger.

	// vividn, 2026-12-11: «when there are tabs, actually section off the top
	// part of the pane to have the tabs, simple vertical lines between them».
	test('a pane of several tabs sections off its top for them: inside the outline, a line between, the content below', async () => {
		await shared.solo(async ({ page }) => {
			await addTab(page, 'repl', 'aliases');
			await leaveLayoutMode(page);
			const repl = pane(page, 'repl');
			const [frame, bar, content] = await Promise.all([boxOf(repl), boxOf(repl.locator('> .titlebar')), boxOf(repl.locator('> .content'))]);
			assert.ok(bar.y >= frame.y && bar.y + bar.height <= frame.y + frame.height, `the row ${JSON.stringify(bar)} is not inside ${JSON.stringify(frame)}`);
			assert.ok(content.y >= bar.y + bar.height - 0.5, `the content (${content.y}) starts under the row's foot (${bar.y + bar.height})`);
			const lines = await repl.locator('> .titlebar [role="tab"]').evaluateAll((tabs) =>
				tabs.map((t) => [getComputedStyle(t).borderInlineStartWidth, getComputedStyle(t).borderTopWidth])
			);
			assert.deepEqual(lines, [['0px', '0px'], ['1px', '0px']], 'not a plain line between the tabs, and no box round them');
			// One tab: no row, the content off the maximize's reach.
			assert.equal(await pane(page, 'tail').evaluate((el) => el.classList.contains('tabbed')), false);
		});
	});

	test('a tap on the open tab renames it, and on another switches to it', async () => {
		await shared.solo(async ({ page }) => {
			await addTab(page, 'repl', 'aliases');
			await leaveLayoutMode(page);
			const tabs = pane(page, 'repl').locator('> .titlebar [role="tab"]');
			await tabs.first().click();
			await pane(page, 'repl').locator('> .titlebar [role="tab"][aria-selected="true"]').filter({ hasText: 'cli' }).waitFor();
			assert.equal(await page.locator('dialog.ask[open]').count(), 0, 'switching asked for a name');
			await tabs.first().click();
			const field = page.locator('dialog.ask input');
			assert.equal(await field.inputValue(), 'cli');
			await field.fill('mine');
			await page.locator('dialog.ask').getByRole('button', { name: 'rename' }).click();
			await tabs.filter({ hasText: exactly('mine') }).waitFor();
		});
	});
});

// vividn, on the deployed build (da-jlgp): «make the maximize icon smaller so
// it fits in its button, also let's move this button to the other side of
// the tabs, ideally it would be in the corner». The size is still that; the
// PLACE was overruled on 2026-09-21 (da-bzhq) — «move the maximize button
// to be before the tab names» — so the corner cases below read the new rule.
describe('the maximize badge, drawn and placed', () => {
	/** The button's box, its `<svg>`'s, and the box the strokes actually cover. */
	async function drawn(page, id) {
		const button = maximizeButton(page, id);
		const [box, svg, ink] = await Promise.all([
			boxOf(button),
			boxOf(button.locator('svg')),
			button.evaluate((el) => {
				const rects = [...el.querySelectorAll('svg path')].map((p) => p.getBoundingClientRect());
				return {
					x: Math.min(...rects.map((r) => r.left)),
					y: Math.min(...rects.map((r) => r.top)),
					right: Math.max(...rects.map((r) => r.right)),
					bottom: Math.max(...rects.map((r) => r.bottom))
				};
			})
		]);
		return { box, svg, ink };
	}

	/** `inner` does not hang out of `outer` on any side. */
	function inside(inner, outer, what) {
		const [left, top, right, bottom] = [
			inner.x,
			inner.y,
			inner.right ?? inner.x + inner.width,
			inner.bottom ?? inner.y + inner.height
		];
		assert.ok(left >= outer.x - 0.5, `${what}: ${left.toFixed(1)} is left of the button's ${outer.x.toFixed(1)}`);
		assert.ok(top >= outer.y - 0.5, `${what}: ${top.toFixed(1)} is above the button's ${outer.y.toFixed(1)}`);
		const [r, b] = [outer.x + outer.width, outer.y + outer.height];
		assert.ok(right <= r + 0.5, `${what}: ${right.toFixed(1)} is right of the button's ${r.toFixed(1)}`);
		assert.ok(bottom <= b + 0.5, `${what}: ${bottom.toFixed(1)} is below the button's ${b.toFixed(1)}`);
	}

	// The glyph was a fixed 16px square in a 16px button with a 1px
	// outline, so it hung a pixel out of every side.
	test('the glyph fits inside its button, on a horizontal bar and on a vertical one', async () => {
		await shared.solo(async ({ page }) => {
			for (const edge of ['top', 'right', 'left', 'bottom']) {
				if (edge !== 'top') {
					await placeBar(page, 'repl', edge);
					await settled(page);
				}
				const { box, svg, ink } = await drawn(page, 'repl');
				assert.ok(box.width >= 16 && box.height >= 16, `the ${edge} bar's button is ${box.width}x${box.height}`);
				inside(svg, box, `the ${edge} bar's glyph box`);
				inside(ink, box, `the ${edge} bar's strokes`);
				// Smaller than the button, which is what «fits» asks for.
				assert.ok(svg.width < box.width, `the ${edge} bar's glyph is ${svg.width}px in a ${box.width}px button`);
			}
		});
	});

	// BIG (da_vmp1152r): vividn, 2026-12-11, of the 14px mark: «right now it
	// is almost invisible», then «move the maximize button to the upper right
	// side of the pane». Drawn at 22px under either pointer, a finger's box
	// at least that, at the pane's upper right, hanging out of the outline
	// less than the 8px gap, so nothing of it lies over a neighbour.
	for (const [pointer, where, floor] of [['a cursor', shared, 24], ['a finger', phone, 24]])
		test(`under ${pointer} the maximize is drawn big, at the upper right, clear of the neighbour`, async () => {
			await where.solo(async ({ page }) => {
				const [outline, box] = await Promise.all([boxOf(pane(page, 'repl')), boxOf(maximizeButton(page, 'repl'))]);
				const seen = await maximizeButton(page, 'repl').evaluate((el) => {
					const before = getComputedStyle(el, '::before');
					const token = (name) => {
						const probe = el.appendChild(document.createElement('i'));
						probe.style.color = `var(${name})`;
						const color = getComputedStyle(probe).color;
						probe.remove();
						return color;
					};
					return {
						width: parseFloat(before.width),
						height: parseFloat(before.height),
						ground: getComputedStyle(el).backgroundColor,
						edge: before.borderTopColor,
						rule: token('--rule'),
						ink: getComputedStyle(el).color,
						bright: token('--ink-bright')
					};
				});
				// No accent outline, and the glyph in the bright ink (da_9ck3jqor).
				assert.equal(seen.edge, seen.rule, 'the maximize is outlined in something other than the rule');
				assert.equal(seen.ink, seen.bright, 'the maximize glyph is not the bright ink');
				assert.equal(seen.width, 22);
				assert.equal(seen.height, 22);
				assert.match(seen.ground, /^rgba\(.*,\s*0\)$/, `the button draws its own ground (${seen.ground})`);
				assert.ok(box.width >= floor && box.height >= floor, `the hit area is ${box.width}x${box.height}, not ${floor}`);
				const drawn = { right: box.x + (box.width + 22) / 2, y: box.y + (box.height - 22) / 2 };
				for (const [axis, out] of [['x', drawn.right - (outline.x + outline.width)], ['y', outline.y - drawn.y]]) {
					assert.ok(out > 0, `the mark is not over the outline across ${axis} (${out.toFixed(1)}px out)`);
					assert.ok(out < 8, `the mark hangs ${out.toFixed(1)}px out across ${axis}, into the neighbour`);
				}
			});
		});

	// A GEAR WHERE A HOLD EDITS (da_9ck3jqor): inside the corner ticks while a
	// hold on the maximize enters the pane's edit mode, gone in layout mode,
	// where the hold does nothing, and on the restore glyph.
	test('the maximize wears a gear only where a hold edits the pane', async () => {
		await phone.solo(async ({ page }) => {
			const gear = maximizeButton(page, 'repl').locator('svg .gear');
			assert.equal(await gear.count(), 1, 'no gear where the hold edits');
			await maximizeButton(page, 'repl').click();
			assert.equal(await gear.count(), 0, 'a gear on the restore glyph');
			await maximizeButton(page, 'repl').click();
			assert.equal(await gear.count(), 1, 'no gear back after the restore');
			await enterLayoutMode(page);
			assert.equal(await gear.count(), 0, 'a gear in layout mode, where the hold edits nothing');
		});
	});

	// THE SAME CLAIM FOR THE REST OF THE ROW (da-wyofs, da-efr4i): the `+` and
	// the `×` draw a `::before` inside a button that is the finger's box, one
	// drawn size under either pointer, and the maximize its own one size.
	test('every badge on the row draws one box, at one size under either pointer', async () => {
		const read = async (where) => {
			let out;
			await where.solo(async ({ page }) => {
				await enterLayoutMode(page);
				out = await page.evaluate(() => {
					const row = document.querySelector('section[data-pane="repl"]');
					const seen = {};
					for (const [name, sel] of [['maximize', 'button.maximize'], ['+', 'button.add'], ['×', 'button.close']]) {
						const el = row.querySelector(sel);
						const own = getComputedStyle(el);
						seen[name] = {
							button: Math.round(el.getBoundingClientRect().width),
							drawn: parseFloat(getComputedStyle(el, '::before').width),
							ownEdge: own.borderTopColor,
							ownGround: own.backgroundColor
						};
					}
					return seen;
				});
			});
			return out;
		};
		const [fine, coarse] = [await read(shared), await read(phone)];
		for (const name of ['maximize', '+', '×']) {
			const [a, b] = [fine[name], coarse[name]];
			assert.equal(b.drawn, a.drawn, `the ${name} draws ${a.drawn} under a cursor and ${b.drawn} under a finger`);
			for (const seen of [a, b]) {
				assert.match(seen.ownEdge, /^rgba\(.*,\s*0\)$/, `the ${name} draws on its button (edge ${seen.ownEdge})`);
				assert.match(seen.ownGround, /^rgba\(.*,\s*0\)$/, `the ${name} grounds its button (${seen.ownGround})`);
			}
		}
		for (const name of ['+', '×']) {
			assert.equal(fine[name].button, 16, `the ${name}'s cursor hit area is ${fine[name].button}`);
			assert.equal(coarse[name].button, 24, `the ${name}'s finger hit area is ${coarse[name].button}`);
		}
		assert.equal(fine['+'].drawn, fine['×'].drawn);
		assert.ok(fine.maximize.drawn > fine['+'].drawn, 'the maximize is no bigger than the `+`');
	});

	// Pointed at, the badge still draws ONE box. `.control.badge`'s hover
	// rule (app.css) colours the BUTTON's border, and the button's border
	// is the one that must never appear — a hover that brought it back
	// would put a second, larger outline round the smaller one, at exactly
	// the moment a reader is looking straight at it. What wins is Svelte's
	// scope class, repeated to outrank a global rule; that is a property of
	// the compiler rather than of this file, so it is asserted here.
	// EVERY BADGE, since da-wyofs put the `+` on the same mechanism: what
	// `.control.badge:hover` (app.css) colours is the BUTTON's border, and
	// the button's border is the one that must never appear. A scoped
	// selector wins that argument only by carrying more weight than a
	// global one, which is arithmetic about the compiler and about a file
	// this one does not own, so it is asserted rather than trusted. The `+`
	// and the `×` are layout mode's (da-vvcxc), so they are read there.
	// The `×` (da-efr4i) is the last. It arrived on the row while
	// da-wyofs was in flight and the two rebased past each other cleanly,
	// which is exactly how a badge comes to draw on its BUTTON while its
	// neighbours draw inside theirs — invisible under a cursor, where the
	// two boxes are the same 16px, and a 24px drawn box beside two 16px
	// ones under a finger. Measured before it was fixed.
	for (const [what, selector] of [
		['maximize', 'button.maximize'],
		['+', 'button.add'],
		['×', 'button.close']
	])
		test(`pointing at the ${what} moves the drawn edge, and does not give the button one`, async () => {
			await shared.solo(async ({ page }) => {
				if (what !== 'maximize') await enterLayoutMode(page);
				const badge = pane(page, 'repl').locator(`:scope > ${selector}, :scope > .titlebar ${selector}`);
				const look = () =>
					badge.evaluate((el) => {
						const own = getComputedStyle(el);
						return {
							hovered: el.matches(':hover'),
							ground: own.backgroundColor,
							ownEdge: own.borderTopColor,
							drawnEdge: getComputedStyle(el, '::before').borderTopColor
						};
					});

				const rest = await look();
				await badge.hover();
				await page.waitForFunction(
					(selector) => document.querySelector(`section[data-pane="repl"] > ${selector}, section[data-pane="repl"] > .titlebar ${selector}`).matches(':hover'),
					selector
				);
				const on = await look();

				assert.ok(on.hovered && !rest.hovered, 'the hover never landed');
				assert.notEqual(on.drawnEdge, rest.drawnEdge, 'the drawn edge did not answer the pointer');
				for (const [when, seen] of [['at rest', rest], ['pointed at', on]]) {
					assert.match(seen.ground, /^rgba\(.*,\s*0\)$/, `${when}: the button draws its own ground (${seen.ground})`);
					assert.match(seen.ownEdge, /^rgba\(.*,\s*0\)$/, `${when}: the button draws its own outline (${seen.ownEdge})`);
				}
			});
		});

	// The maximize is the SECTION's (da_vmp1152r): at the upper right
	// whatever edge a stored bar is on, and pressing it there maximizes.
	for (const edge of ['top', 'left']) {
		test(`on a ${edge} bar the badge is at the pane's upper right`, async () => {
			await shared.solo(async ({ page }) => {
				await addTab(page, 'repl', 'aliases');
				await leaveLayoutMode(page);
				await moveBar(page, 'repl', edge, 'start');
				await settled(page);
				const [max, frame] = await Promise.all([boxOf(maximizeButton(page, 'repl')), boxOf(pane(page, 'repl'))]);
				assert.ok(max.x + max.width > frame.x + frame.width && max.y < frame.y, `the badge ${JSON.stringify(max)} is not at the upper right of ${JSON.stringify(frame)}`);
				await press(page, 'repl');
				assert.deepEqual(await titles(page), ['aliases']);
			});
		});
	}

});
