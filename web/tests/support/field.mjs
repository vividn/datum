// A field is made and edited in the fields widget (da_pv312ken): a new one in its Basics, where its kind makes it, and
// one there is on its page, whose square opens the same Basics and whose buttons open its sections (da_pdggtk45),
// each saved as it is left. The widget is a tab, or on a desktop the place modal (da-jozgv), or a pane someone put it
// in: never the copy a tab slides in as (`.beside`), thrown away when it lands (da-6du3o), nor one in a tab behind
// (`.behind`), as a place left stays on the bar (da_1519fev6).

import { shellSplit } from '../../src/lib/shellSplit.ts';
import { redraw } from './app.mjs';

const FRONT = ':not(.beside *, .behind *)';

/** The fields widget, wherever it is drawn. */
export const W = `:is(.host[data-widget="fieldlist"], dialog[data-place="fieldlist"])${FRONT}`;

/** A field's Basics, one there is or a new one's. */
export const BASICS = `[data-basics]${FRONT}`;

/** A field's section: `basics` (Appearance), `data` or `aliases`. */
export const FIELD_FORM = `.field-form${FRONT}`;
export const PANEL = `${FIELD_FORM} [data-panel]`;

/**
 * A new field's making as an echo reads it — ONE `setup F --from-json J --track` (da-2pbvd) — as the line without J,
 * and J parsed: the shell's quoting of the JSON is none of a test's business.
 */
export function declared(text) {
	const argv = shellSplit(text.trim());
	const [json] = argv.splice(3, 1);
	return { line: argv.join(' '), spec: JSON.parse(json) };
}

/** `field`'s spec as the CLI reads it. */
export const specOf = async (app, field) => JSON.parse((await app.run(['setup', field, '--json'])).stdout);

/**
 * Open the fields widget on `field` as the console does: its page, then on it `tab`, its Basics (`square`) or a
 * section; with no field the presets and «manual setup», and with a name of no field that new field's Basics.
 * With `tab` the page is redrawn first, since a field made through the seam's quiet door is none of its fields yet.
 * `saved` is `datum.field`'s answer, what made the new field or null when left, BOXED: awaiting this must not await
 * the making. Nor may a test that never awaits it be failed by it: a page closed under a test that threw rejects it
 * with «Target page closed», which node would report in place of what the test threw (da-w3y9q).
 */
export async function openField(page, field = '', tab) {
	await leaveField(page);
	if (tab) await redraw(page);
	const saved = page.evaluate((f) => window.datum.field(f), field);
	saved.catch(() => {});
	if (tab) {
		await page.locator(`${W} [data-field-page="${field}"]`).waitFor();
		// A place left keeps the view it was on (da_1519fev6).
		const back = page.locator(`${W} [data-back-to-page]`);
		if (await back.count()) await back.click();
		await page.locator(`${W} ${tab === 'square' ? 'button[data-square]' : `[data-configure="${tab}"]`}`).click();
		await page.locator(tab === 'square' ? `${BASICS} input.description` : FIELD_FORM).waitFor();
	}
	return { saved };
}

/** Leave the place, as its × or the back does, and what is open in it: a new field is dropped, an edit saved. */
export async function leaveField(page) {
	const left = await page.evaluateHandle(() => {
		const { shell } = window.datum;
		const place = document.querySelector('dialog.sheet[data-place]') ?? (shell.inPlace() ? document.querySelector('.tab-body.kept:not(.behind)') : null);
		if (place) shell.leavePlace();
		return place;
	});
	// Gone, or behind: a place left stays on the bar (da_1519fev6), its tab kept mounted where layouts are.
	await page.waitForFunction((place) => !place?.isConnected || place.matches('.behind'), left);
	await page.waitForFunction(() => window.__datumInflight === 0);
}

/** Leave the section or Basics that is open for its field's page, which writes what was edited, and answer what the write ran. */
export async function saveField(page) {
	const before = await page.evaluateHandle(() => window.datum.bar.last());
	await page.locator(`${W} [data-back-to-page]`).click();
	const last = await page.waitForFunction((b) => window.datum.bar.last() !== b && window.datum.bar.last(), before);
	return (await last.jsonValue()).result;
}

/** Name a new field on the presets' «manual setup» card and press setup: its Basics. */
export async function nameField(page, field) {
	await page.locator(`${W} form.manual input.field`).fill(field);
	await page.locator(`${W} form.manual button.setup`).click();
	await page.locator(BASICS).waitFor();
}

/** Choose a kind on the Basics that are open: a new field's makes it, and its page is waited for. */
export async function chooseKind(page, verb) {
	await page.locator(`${BASICS} [data-verb="${verb}"]`).click();
	await page.locator(BASICS).waitFor({ state: 'detached' });
	await page.locator(`${W} [data-field-page]`).waitFor();
}

/** Pick the `nth` color of the open Basics' swatch, and answer it. */
export async function color(page, nth) {
	const swatch = page.locator(`${BASICS} button[aria-label^="the field's color:"]`);
	await swatch.click();
	const set = page.locator(`dialog.sheet [aria-label="the field's color, choose"]`);
	await set.locator('[role="option"]').nth(nth).click();
	await set.waitFor({ state: 'detached' });
	return swatch.getAttribute('data-color');
}

/**
 * Give the open section's field the image `svg` as its symbol (da-rpfws): its
 * symbol tile opens the picker, whose «image (svg)» takes the file, and the
 * tile shows it once read: this image, since a field may show another
 * already, and the file is read, and the picker closed, a moment later (da-28k9h).
 */
export async function pickImage(page, name, svg) {
	const tile = page.locator(`${FIELD_FORM} .tile[aria-expanded][aria-label^="the field's symbol:"]`);
	await tile.click();
	await page.locator(`${FIELD_FORM} .picker input[type="file"]`).setInputFiles({ name, mimeType: 'image/svg+xml', buffer: Buffer.from(svg) });
	const src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
	await page.locator(`${FIELD_FORM} .tile[aria-label="the field's symbol: image"][data-icon] img[src="${src}"]`).waitFor();
}
