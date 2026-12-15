// The sync guide (da-oyvsz): how to use the Sync widget, in plain words, in
// the docs widget as `widgets/sync.md`. vividn, 2026-10-15: «a nice sync widget web help text should
// be made as well to describe how to use it».
//
// The Help button on the Sync widget tours the widget (da-7dflk), the tour
// ending in the guide, which the docs list too: the widget's own `?` became its
// «sync logs» (da_xjct6cm1). The welcome's «Syncing your
// devices» was a third until the welcome became short (da-uzyih.19). Then
// a walk through the widget as a person takes it — the bar's Sync, Turn on
// sync, a device connecting, its notice, More, and a join link opened in a
// browser — and every control the guide names (in bold) is one the walk
// saw, in those words. The guide is the sync kind's, in its registry entry
// (da-oefd0).

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp } from './support/app.mjs';
import { DESKTOP, along, rootTab, widgetPane } from './support/layout.mjs';
import { nativeCopy, relayed, startRelay, withWallClock } from './support/sync.mjs';
import { WIDGET } from './support/syncactions.mjs';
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

const shared = sharedApp({ ...DESKTOP });
const PAGE = JSON.stringify(along('column', widgetPane('welcome', 'welcome'), widgetPane('sync', 'sync')));

/** The sync guide in the docs, opened from Home's Docs, as a person reads it. */
async function docsGuide(page) {
	await page.locator('button[data-open="docs"]').click();
	await page.locator('dialog.sheet[open][data-place="docs"] a[data-doc="widgets/sync.md"]').first().click();
	const article = page.locator('dialog.sheet[open][data-place="docs"] article.doc[data-doc="widgets/sync.md"]');
	await article.locator('h1').waitFor();
	return article;
}

describe('the sync guide opens from', () => {
	// Since da-7dflk the Help button, then the widget, tours it, and the tour's «read more» is its guide in the docs.
	test('the Help button, then the Sync widget: its tour, and nothing in the widget runs', async () => {
		await shared.solo(async ({ page }) => {
			await page.locator('.top-bar button.help[data-command="help"]').click();
			await page.locator(`${WIDGET} .actions.add`).getByRole('button', { name: 'Add device' }).click();
			await page.locator('.tour .say').waitFor();
			assert.equal(await page.locator('.tour').getAttribute('data-do'), null, 'it opened on a step that invites');
			await page.keyboard.press('Escape');
			await page.locator('.tour').waitFor({ state: 'detached' });
			assert.equal(await page.locator(`${WIDGET} dialog[data-add-device]`).count(), 0, 'the modal opened');
		}, PAGE);
	});
});

test('every control the guide names is one the widget shows, walked as a person walks it', async () => {
	const native = await nativeCopy(relay);
	const seen = [];
	let named = [];
	const look = async (locator) => seen.push(await locator.innerText());
	try {
		await withWallClock(
			async (app) => {
				const { page } = app;
				await app.goto('/');
				// The guide, in the docs, from Home.
				await page.evaluate(() => window.datum.shell.open('welcome'));
				named = await (await docsGuide(page)).locator('strong').allInnerTexts();
				await page.keyboard.press('Escape');
				await page.locator('dialog.sheet[open][data-place="docs"]').waitFor({ state: 'detached' });

				// Where it is: Sync, a destination on a fresh device's bar (da_ny50xf4t).
				const sync = rootTab(page, 'sync');
				await look(sync);
				await sync.click();
				const widget = page.locator(WIDGET);
				await look(widget);

				// Connect a second device: this one named in its settings (da-5wlnr, da-yts41), the QR, and the other device redeeming it.
				await widget.locator('header button.settings').click();
				const edit = page.locator('dialog[data-sync-settings]');
				await edit.getByLabel('This device’s name').fill('desk');
				await look(edit);
				await edit.getByRole('button', { name: 'Save' }).click();
				await until(() => widget.locator('header .device').innerText(), (t) => t === 'desk');
				await widget.locator('.actions.add').getByRole('button', { name: 'Add device' }).click();
				const adding = widget.locator('dialog[data-add-device]');
				await adding.locator('form.enter input').waitFor();
				await look(adding);
				await adding.getByRole('button', { name: 'Read and write' }).click();
				const offer = widget.locator('.offer[data-db="datum"]');
				await offer.locator('.qr svg').waitFor();
				await offer.locator('summary', { hasText: 'join from a terminal' }).click();
				await look(offer);
				const ticket = /datum sync chain join '([^']+)'/.exec(await offer.locator('.ticket').innerText())[1];
				const joined = await native.run(['sync', 'chain', 'join', ticket]);
				assert.equal(joined.code, 0, joined.stderr);
				await until(() => widget.locator('.grid tbody tr').count(), (n) => n === 2);
				// The chain it started names this device as kept in its settings.
				assert.equal(JSON.parse((await app.run(['sync', 'status', '--json'])).stdout).this.label, 'desk');
				// It joined: the ⚠, and Sync's line with OK.
				await widget.locator('.notice').getByRole('button', { name: 'OK' }).waitFor();
				await page.locator('.top-bar').getByRole('button', { name: 'sync notices' }).waitFor();
				await look(widget);
				await offer.getByRole('button', { name: 'Done' }).click();
				await widget.locator('.actions.protect').waitFor();
				await look(widget);
				// The grid: datum's column first, a database in no chain folded behind «other dbs ›» (da-opbpa).
				await app.run(['--db', 'notes', 'occur', 'jot']);
				await app.goto('/sync');
				const fold = widget.locator('.grid button.fold');
				await look(fold);
				await fold.click();
				await until(() => fold.innerText(), (t) => t === '‹ fewer');
				await look(widget.locator('.grid'));
				// The other device's cell opens its acts, and the database's name its menu (da-dxng1).
				await widget.locator('.grid tbody tr:not(.here) td[data-db="datum"] button.cell').click();
				await look(widget.locator('.grid .pair'));
				await widget.locator('.grid thead th[data-db="datum"] button.name').click();
				await look(widget.locator('.grid .dbmenu'));
				// And the other device's name its menu: Rename, Remove, Sync all (da-jlyyr).
				await widget.locator('.grid tbody tr:not(.here) th button.name').click();
				await look(widget.locator('.grid .devmenu'));

				// The other side: a join link opened in a browser, on a database in no chain.
				const serving = native.spawn(['sync', 'chain', 'invite']);
				const [, link] = await until(() => /datum sync chain join '([^']+)'/.exec(serving.stdout), Boolean);
				await app.goto(`/sync/join?db=phone#${link.split('#').pop()}`);
				const card = page.locator('.card.join');
				await card.getByRole('button', { name: 'Join', exact: true }).waitFor();
				await look(card);
				await card.getByRole('button', { name: 'Join', exact: true }).click();
				await card.locator('.done').waitFor({ timeout: 60_000 });
				// Each device now lists the other.
				await until(() => page.locator(`${WIDGET} .grid tbody tr`).count(), (n) => n >= 2);
			},
			{ prepare: relayed(relay), viewport: DESKTOP.viewport, home: null }
		);
	} finally {
		await native.close();
	}
	const shown = seen.join('\n').replace(/\s+/g, ' ');
	assert.ok(named.length >= 10, `the guide names ${named.length} controls`);
	for (const word of named) assert.ok(shown.includes(word.replace(/\s+/g, ' ')), `the guide says «${word}», which the widget never showed:\n${shown}`);
});
