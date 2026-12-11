// The Sync widget's «Add device» (da_jo4qko08, before it da-48kc3): a modal
// whose two choices share the page's database, read and write or read only,
// and whose field takes another device's code. vividn, 2026-11-10: «the share
// links should let you copy code, copy url, copy cli command, and show qr
// code»; 2026-12-07: «have "Add device" "Integrate with AI" "Add Sync Vault"
// buttons that appear below the sync grid, each of which open a modal and walk
// the user through doing this». So a share's panel draws its QR and copies
// each of the three, in the role it shares, the CLI command by the icon in its
// box (da-2bhpz); a link or a bare code opens the join card.

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { devices } from 'playwright';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { nativeCopy, relayed, startRelay, withWallClock } from './support/sync.mjs';
import { DESKTOP, WIDGET, share } from './support/syncactions.mjs';
import { until } from './support/until.mjs';

let relay;
before(async () => {
	await startApp();
	relay = await startRelay();
});
after(async () => {
	await relay?.stop();
	await stopApp();
});

const SCREENS = [
	{ name: 'phone', options: { device: devices['iPhone 12'], viewport: { width: 390, height: 844 }, resize: true } },
	{ name: 'desktop', options: { viewport: DESKTOP } }
];
const CHOICES = ['Read and write', 'Read only', 'Open'];

/** The clipboard, kept in the page: every text a copy wrote, in order. */
const holdClipboard = (page) =>
	page.addInitScript(() => {
		window.__copied = [];
		Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: (t) => (window.__copied.push(t), Promise.resolve()) } });
	});

/** A share in «Add device»: its panel, once its QR is drawn, and the join link it offers. */
async function shared(widget, reader = false) {
	const offer = await share(widget, reader);
	await offer.locator('.qr svg').waitFor();
	const [, link] = /datum sync chain join '([^']+)'/.exec(await offer.locator('.ticket').textContent());
	return { offer, link };
}

describe('the sync widget’s Add device (da_jo4qko08)', () => {
	for (const screen of SCREENS) {
		test(`${screen.name}: each choice opens its panel with the QR, Copy code, Copy URL and the CLI command’s copy icon, in its role`, async () => {
			await withApp(
				async (app) => {
					const { page } = app;
					await holdClipboard(page);
					await app.goto('/sync');
					const widget = page.locator(WIDGET);
					// Under the grid, the three modals (da_v9x8za8k), and none of the old ways in.
					const add = widget.locator('.actions.add[data-db="datum"]');
					await add.locator('[data-add="vault"]').waitFor();
					assert.deepEqual(await add.getByRole('button').allInnerTexts(), ['Add device', 'Integrate with AI', 'Add Sync Vault']);
					for (const gone of ['Share write access', 'Share read access', 'Enter code', '+ add device ▾', 'Add agent ▾'])
						assert.equal(await widget.getByRole('button', { name: gone, exact: true }).count(), 0, gone);
					await add.getByRole('button', { name: 'Add device' }).click();
					const sheet = widget.locator('dialog[data-add-device]');
					assert.deepEqual(await sheet.locator('.sheet-body').getByRole('button').allInnerTexts(), CHOICES);
					for (const [reader, role, words] of [
						[false, 'member', /Share write access to datum: the other device reads and writes it/],
						[true, 'reader', /Share read access to datum: the other device reads it, writing nothing/]
					]) {
						const { offer, link } = await shared(widget, reader);
						assert.equal(await offer.getAttribute('data-role'), role);
						assert.match(await offer.locator('.head').innerText(), words);
						assert.match(link, /\/sync\/join#[^\s#]+$/);
						const own = await offer.locator('.actions button').allInnerTexts();
						assert.deepEqual(
							own.filter((l) => l !== 'Share'),
							['Copy code', 'Copy URL', 'Done']
						);
						for (const copy of ['Copy code', 'Copy URL']) await offer.getByRole('button', { name: copy }).click();
						assert.equal(await offer.locator('.copied').innerText(), 'Copied the URL.');
						await offer.locator('summary', { hasText: 'join from a terminal' }).click();
						const icon = offer.locator('.ticket').getByRole('button', { name: 'Copy CLI command' });
						// A copy changes nothing in the database: no double outline (da-1azds).
						assert.equal(await icon.getAttribute('data-act'), 'copy');
						await icon.click();
						await until(() => page.evaluate(() => window.__copied.length), (n) => n === 3);
						// The code is the ticket alone, the URL the join link, the command the one a terminal runs.
						assert.deepEqual(await page.evaluate(() => window.__copied.splice(0)), [link.split('#').pop(), link, `datum sync chain join '${link}'`]);
						await offer.getByRole('button', { name: 'Done' }).click();
						await sheet.waitFor({ state: 'detached' });
					}
				},
				{ prepare: relayed(relay), ...screen.options }
			);
		});

		test(`${screen.name}: Add device’s field, given a link, and a bare code, opens the join card`, async () => {
			await withApp(
				async (app) => {
					const { page } = app;
					await app.goto('/sync');
					const widget = page.locator(WIDGET);
					const { offer, link } = await shared(widget);
					await offer.getByRole('button', { name: 'Done' }).click();

					const sheet = widget.locator('dialog[data-add-device]');
					for (const typed of [link, `  ${link.split('#').pop()}  `]) {
						await widget.locator('.actions.add').getByRole('button', { name: 'Add device' }).click();
						const enter = sheet.locator('form.enter');
						await enter.getByLabel('its code or link').fill(typed);
						await enter.getByRole('button', { name: 'Open' }).click();
						const card = page.locator('.card.join');
						await card.locator('.what li').first().waitFor();
						assert.match(await card.locator('.what').innerText(), /^Join the sync chain of /);
						assert.equal(await sheet.count(), 0, 'the modal goes once the card opens');
						await card.getByRole('button', { name: 'Dismiss' }).click();
						await card.waitFor({ state: 'detached' });
					}
				},
				{ prepare: relayed(relay), ...screen.options }
			);
		});
	}

	test('Read only admits a device that only reads: its cell is a reader’s', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					const { page } = app;
					await app.goto('/sync');
					const widget = page.locator(WIDGET);
					const { offer, link } = await shared(widget, true);
					const joined = await native.run(['sync', 'chain', 'join', link]);
					assert.equal(joined.code, 0, joined.stderr);
					await offer.locator('.joined').waitFor();
					const cell = widget.locator('.grid tbody tr:not(.here) td[data-db="datum"]');
					await until(() => cell.getAttribute('data-state').catch(() => null), (s) => s === 'reader');
					// Another device, once this one is used, is shared in the same role.
					await offer.getByRole('button', { name: 'Add another device' }).click();
					await widget.locator('.offer[data-role="reader"] .qr svg').waitFor();
				},
				{ prepare: relayed(relay), viewport: DESKTOP }
			);
		} finally {
			await native.close();
		}
	});
});
