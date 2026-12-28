// What more than one of the Sync widget's action files needs: `syncactions`,
// `syncactions-leave` and `syncactions-purge` (da-xwjul).

import assert from 'node:assert/strict';
import { generateKeyPairSync } from 'node:crypto';

export const WIDGET = 'section.pane[data-title="sync"]';
export const DESKTOP = { width: 1280, height: 800 };
export const AT_DATUM_DAY = { origin: 'https://datum.day', viewport: DESKTOP };

/** The Sync widget `widget` once its share's QR is drawn; one that draws none fails saying what the widget says instead (da-ssci6). */
export const drawn = (widget, timeout) =>
	widget
		.locator('.offer .qr svg')
		.waitFor({ timeout })
		.catch(async (cause) => {
			const said = await widget.locator('[role=status], [role=alert], .offer .head').allInnerTexts();
			throw new Error(`no QR drawn: the widget says ${JSON.stringify(said)}`, { cause });
		});

export const endpointId = () =>
	generateKeyPairSync('ed25519').publicKey.export({ format: 'der', type: 'spki' }).subarray(-32).toString('hex');

/** `datum <argv>` in the page, whatever it exits with. */
export const runIn = (app, argv, stdin = '') => app.page.evaluate(([a, s]) => window.datum.runQuiet(a, s), [argv, stdin]);

export async function cli(app, argv, stdin) {
	const r = await runIn(app, argv, stdin);
	assert.equal(r.code, 0, `${argv.join(' ')}: ${r.stderr}`);
	return r.stdout;
}

/** `home` in an open chain with a member `label` beside this copy, admitted as a session admits one, by an invite of `more`; its endpoint. */
export async function openChain(app, label = 'phone', more = []) {
	const { secret } = JSON.parse(await cli(app, ['--db', 'home', 'sync', 'new-invite', '--expires', '1d', ...more]));
	const phone = endpointId();
	await cli(app, ['--db', 'home', 'sync', 'handshake', phone, '--label', label, '--addr', '{}', '--invite', secret, '--chain', '']);
	return phone;
}

export const members = async (app) => JSON.parse(await cli(app, ['--db', 'home', 'sync', 'chain', 'list', '--json']));

/** A passkey the page can make and use, with the user verified; `more`, its other options (`hasPrf`). The CDP session comes back. */
export async function authenticator(page, more = {}) {
	const cdp = await page.context().newCDPSession(page);
	await cdp.send('WebAuthn.enable');
	const { authenticatorId } = await cdp.send('WebAuthn.addVirtualAuthenticator', {
		options: {
			protocol: 'ctap2',
			transport: 'internal',
			hasResidentKey: true,
			hasUserVerification: true,
			isUserVerified: true,
			automaticPresenceSimulation: true,
			...more
		}
	});
	return { cdp, authenticatorId };
}

/**
 * The Sync widget `widget`'s share of its database (da_jo4qko08): «Add device», then «Read and write», or «Read only»
 * where `reader`. Its panel, in the modal.
 */
export async function share(widget, reader = false) {
	if (!(await widget.locator('dialog[data-add-device]').count())) await widget.locator('.actions.add button[data-add="device"]').click();
	await widget.locator(`dialog[data-add-device] button[data-share="${reader ? 'read' : 'write'}"]`).click();
	return widget.locator('dialog[data-add-device] .offer');
}

/** `db`'s admins in the Manage modal under the widget (da_jo4qko08), opened by the line at its foot. */
export async function manage(page, db = 'home') {
	if (!(await page.locator(`${WIDGET} dialog[data-manage]`).count())) await page.locator(`${WIDGET} .protect[data-db="${db}"]`).getByRole('button', { name: 'Manage' }).click();
	return page.locator(`${WIDGET} dialog[data-manage] .chain[data-db="${db}"]`);
}

/** The Manage modal closed, by its ×, and gone: a `manage` right after must not find it closing. */
export async function closeManage(page) {
	const sheet = page.locator(`${WIDGET} dialog[data-manage]`);
	await sheet.locator('button.close').click();
	await sheet.waitFor({ state: 'detached' });
}

/** Lock `home`'s chain with a new passkey, in the widget's Manage modal, closed again once it is locked. */
export async function addAdmin(page) {
	const chain = await manage(page);
	await chain.getByRole('button', { name: 'add admin' }).click();
	await page.locator('dialog.ask input').fill('my phone');
	await page.locator('dialog.ask').getByRole('button', { name: 'add' }).click();
	await chain.locator('.admin').waitFor();
	await closeManage(page);
}

/** `act` chosen in the dropdown of `label`'s grid cell in `db` (da-5wlnr: the grid is the one list of devices). */
export async function cellAct(page, label, db, act) {
	const cell = page.locator(`${WIDGET} .grid button.cell[aria-label^="${label} in ${db}: "]`);
	if ((await cell.getAttribute('aria-expanded')) !== 'true') await cell.click();
	await page.locator(`${WIDGET} .grid .pair[data-db="${db}"] button[data-do="${act}"]`).click();
}

/** `db`'s menu, opened by its name at the head of its column (da-dxng1). */
export async function dbMenu(page, db) {
	const name = page.locator(`${WIDGET} .grid thead th[data-db="${db}"] button.name`);
	if ((await name.getAttribute('aria-expanded')) !== 'true') await name.click();
	return page.locator(`${WIDGET} .grid .dbmenu[data-db="${db}"]`);
}

/** The grid's device rows' labels. */
export const gridLabels = (page) => page.locator(`${WIDGET} .grid tbody th`).allInnerTexts();

/** Another device's menu, opened by its name at the head of its grid row (da-jlyyr). */
export async function deviceMenu(page, label) {
	const name = page.locator(`${WIDGET} .grid tbody th`).getByRole('button', { name: label, exact: true });
	if ((await name.getAttribute('aria-expanded')) !== 'true') await name.click();
	return page.locator(`${WIDGET} .grid .devmenu`);
}

/** What a mouse drag from the start of `from` to the end of `to` selects (da_m8g7devf); the selection cleared after. */
export async function dragged(page, from, to) {
	const [a, b] = [await from.boundingBox(), await to.boundingBox()];
	await page.mouse.move(a.x + 1, a.y + a.height / 2);
	await page.mouse.down();
	await page.mouse.move(b.x + b.width - 1, b.y + b.height / 2, { steps: 5 });
	await page.mouse.up();
	const text = await page.evaluate(() => {
		const text = String(getSelection());
		getSelection().removeAllRanges();
		return text;
	});
	if (text) return text;
	// Nothing taken: say what each end met, and where the boxes stand now (da_x74guktg).
	const met = await page.evaluate(
		([p, q]) =>
			[p, q].map(([x, y]) => {
				const el = document.elementFromPoint(x, y);
				return el ? `${el.tagName.toLowerCase()}.${[...el.classList].join('.')} «${el.textContent.slice(0, 40)}» (${getComputedStyle(el).userSelect})` : 'nothing';
			}),
		[
			[a.x + 1, a.y + a.height / 2],
			[b.x + b.width - 1, b.y + b.height / 2]
		]
	);
	const box = (r) => JSON.stringify(r && { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) });
	throw new Error(`dragged: the drag selected nothing: it began on ${met[0]} and ended on ${met[1]}; from ${box(a)} now ${box(await from.boundingBox())}, to ${box(b)} now ${box(await to.boundingBox())}`);
}

/** What selecting all of `el` takes, as Ctrl+A would: nothing for a button (a drag over one would press it). */
export const taken = (el) =>
	el.evaluate((el) => {
		getSelection().selectAllChildren(el);
		const text = String(getSelection());
		getSelection().removeAllRanges();
		return text;
	});
