// datum.day syncs (da-6kpj5): the page's endpoint, through a local relay.
//
// Every copy here is real: the browser's is the wire crate in the sync
// worker with the CLI as its store, a native one is `datum` itself, and the
// relay is iroh's. What a test asserts is what the copies HOLD — their
// `sync pipe verify` hashes and their entries — never what the page says it did.
// The native-copy cases are sync-native.test.mjs; the several-tabs cases
// are sync-tabs.test.mjs and sync-tabs-leader.test.mjs.

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp } from './support/app.mjs';
import { countOf, nativeCopy, relayed, startRelay, verifyOf, withWallClock } from './support/sync.mjs';
import { until } from './support/until.mjs';
import { PHONE } from './support/layout.mjs';
import { SHAPES } from './support/iphone.mjs';
import { WIDGET, drawn } from './support/syncactions.mjs';
import { resolveLibAsSource } from './support/libhook.mjs';

resolveLibAsSource();
const { browserDeviceName } = await import('../src/lib/clientId.ts');

let relay;
before(async () => {
	await startApp();
	relay = await startRelay();
});
after(async () => {
	await relay?.stop();
	await stopApp();
});

/** The endpoint `app`'s tab says its database's sync runs on. */
const endpointOf = (app) => app.page.evaluate(() => window.datum.sync.states().datum?.endpoint);

describe('a sync chain started in the page', () => {
	test('holds this browser as its first member, under its own client, and the tab starts an endpoint', async () => {
		await withWallClock(
			async (app) => {
				// The first invite starts an open chain: no admin, no key.
				const invite = await app.run(['sync', 'new-invite']);
				assert.equal(invite.code, 0, invite.stderr);
				assert.deepEqual(JSON.parse((await app.run(['sync', 'chain', 'list', '--json'])).stdout).admins, []);
				const client = await app.page.evaluate(() => localStorage.getItem('datum-client-id'));
				const members = JSON.parse((await app.run(['sync', 'chain', 'list', '--json'])).stdout).members;
				assert.deepEqual(
					members.map((m) => [m.client, m.kind, m.this]),
					[[client, 'web', true]]
				);
				assert.equal((await app.run(['sync', 'chain', 'rename', 'kitchen'])).code, 0);
				// A `sync` command that wrote: the leader reads the setup again.
				assert.match(await until(() => endpointOf(app), Boolean), /^[0-9a-f]{64}$/);
			},
			{ prepare: relayed(relay) }
		);
	});
});

describe("a browser's device key (da-n0uj1.2)", () => {
	test('binds each database in the profile to one device, kept across a reload', async () => {
		await withWallClock(
			async (app) => {
				const deviceOf = async (db) => {
					const list = await app.run(['--db', db, 'sync', 'chain', 'list', '--json']);
					assert.equal(list.code, 0, list.stderr);
					return JSON.parse(list.stdout).members[0].device;
				};
				for (const db of ['datum', 'other']) {
					const invite = await app.run(['--db', db, 'sync', 'new-invite']);
					assert.equal(invite.code, 0, invite.stderr);
				}
				const device = await deviceOf('datum');
				assert.match(device, /^[0-9a-f]{64}$/);
				assert.equal(await deviceOf('other'), device);
				await app.reload();
				const status = JSON.parse((await app.run(['sync', 'status', '--json'])).stdout);
				assert.equal(status.this.device, device);
			},
			{ prepare: relayed(relay) }
		);
	});
});

/** Two browser profiles, `a` and `b`, each syncing through the relay. */
const twoBrowsers = (body) =>
	withWallClock((a) => withWallClock((b) => body(a, b), { prepare: relayed(relay) }), { prepare: relayed(relay) });

/** A join link for a new invite on `a`'s `datum` (da-l9kdr), as its Sync widget shows one. */
const linkFrom = (a) => a.page.evaluate(async () => `${location.origin}/sync/join#${await window.datum.sync.offer('datum')}`);

/** `left` written on `a` and `right` on `b` are on both, the copies agree, and a write on `a` after reaches `b` by itself. */
async function converged(a, b) {
	assert.equal(await verifyOf(a), await verifyOf(b));
	assert.equal(await countOf(b, 'left'), 1);
	assert.equal(await countOf(a, 'right'), 1);
	await a.run(['occur', 'later', '-t', '1000']);
	await until(() => countOf(b, 'later'), (n) => n === 1);
}

describe('a browser joins a chain (da-l9kdr)', () => {
	test('through the join link: the card names the inviter, its chain and the database, and joins on a tap', async () => {
		await twoBrowsers(async (a, b) => {
			await a.run(['occur', 'left', '-t', '0800']);
			await b.run(['occur', 'right', '-t', '0900']);
			const link = await linkFrom(a);
			const chain = JSON.parse((await a.run(['sync', 'status', '--json'])).stdout).chain;
			await b.goto(link);
			// The ticket left the address bar with the `goto` to `/`.
			assert.equal(new URL(b.page.url()).hash, '');
			const card = b.page.locator('.card.join');
			const join = card.getByRole('button', { name: 'Join', exact: true });
			await join.waitFor();
			// It holds an entry, so a new database is offered: this one is chosen instead (da-bedyz).
			await card.getByLabel('Join with').selectOption('datum');
			// What it names: the inviter, its chain, this database, and when the link expires.
			const words = await card.locator('.what').innerText();
			for (const fact of ['«datum.day»', chain.slice(0, 10), '«datum»']) assert.ok(words.includes(fact), `${fact}: ${words}`);
			assert.match(words, /\b\d\d:\d\d\b/);
			await join.click();
			await card.locator('.done').waitFor();
			await converged(a, b);

			// Opened again, the link offers to join again, as a revoked device rejoins (da-j8c4l).
			await b.goto(link);
			await card.getByLabel('Join with').selectOption('datum');
			// It says one thing more, of «datum»: that it is in this chain already.
			const lines = card.locator('.what li');
			await until(() => lines.count(), (n) => n === 3);
			assert.ok((await lines.nth(1).innerText()).includes('«datum»'));
			assert.equal(await join.count(), 1);
		});
	});

	test('in a chain of its own, it joins: its chain is replaced, its entries come along (da-h7pnc)', async () => {
		await twoBrowsers(async (a, b) => {
			await a.run(['occur', 'left', '-t', '0800']);
			await b.run(['occur', 'right', '-t', '0900']);
			assert.equal((await b.run(['sync', 'new-invite'])).code, 0);
			const link = await linkFrom(a);
			const chain = JSON.parse((await a.run(['sync', 'status', '--json'])).stdout).chain;
			await b.goto(link);
			const card = b.page.locator('.card.join');
			const join = card.getByRole('button', { name: 'Join', exact: true });
			await join.waitFor();
			await card.getByLabel('Join with').selectOption('datum');
			// It says one thing more, of «datum»: that its own chain is replaced.
			const lines = card.locator('.what li');
			assert.equal(await lines.count(), 3);
			assert.ok((await lines.nth(1).innerText()).includes('«datum»'));
			await join.click();
			await card.locator('.done').waitFor();
			await converged(a, b);
			assert.equal(JSON.parse((await b.run(['sync', 'status', '--json'])).stdout).chain, chain);

			// In a chain of two now, an invite to that chain admits it again, as a revoked device rejoins (da-j8c4l).
			const ticket = (await linkFrom(a)).split('#')[1];
			const again = await b.page.evaluate(
				(t) => window.datum.sync.connect('datum', t).then(() => 'joined', (e) => e.message),
				ticket
			);
			assert.equal(again, 'joined');
			assert.equal(JSON.parse((await b.run(['sync', 'status', '--json'])).stdout).chain, chain);
		});
	});

	test('through the prompt bar: `sync chain join <link>` joins, and no history keeps the ticket', async () => {
		await twoBrowsers(async (a, b) => {
			await a.run(['occur', 'left', '-t', '0800']);
			await b.run(['occur', 'right', '-t', '0900']);
			const link = await linkFrom(a);
			const ticket = link.split('#')[1];
			await b.submit(`sync chain join ${link}`);
			assert.match((await b.stdouts()).at(-1), /verify ok/);
			assert.equal((await b.echoes()).at(-1), 'sync chain join <ticket>');
			await converged(a, b);
			const kept = await b.page.evaluate(() => localStorage.getItem('datum.repl.v1'));
			assert.ok(kept.includes('sync chain join <ticket>'), kept);
			assert.ok(!kept.includes(ticket), 'the ticket is in the stored scrollback or history');
		});
	});
});

describe('the name a browser joins as (da-uyyyg, da-ec397)', () => {
	/** `app`'s own label and endpoint, as its `sync status` has them. */
	const self = async (app) => JSON.parse((await app.run(['sync', 'status', '--json'])).stdout).this;
	/** The name `app`'s browser offers itself as, read from its user agent. */
	const ua = async (app) => browserDeviceName(await app.page.evaluate(() => navigator.userAgent));

	/**
	 * Open a join link to `native`'s chain in `app`, the card's name field filled in as it comes:
	 * `offered`, the name the chain its database is in names it by, else the browser's (da-ec397).
	 */
	async function card(app, native, offered) {
		offered ??= await ua(app);
		const serving = native.spawn(['sync', 'chain', 'invite']);
		const [, link] = await until(() => /datum sync chain join '([^']+)'/.exec(serving.stdout), Boolean);
		await app.goto(`/sync/join#${link.split('#').pop()}`);
		const card = app.page.locator('.card.join');
		const name = card.getByLabel('This device’s name');
		await name.waitFor();
		assert.equal(await name.inputValue(), offered);
		return { card, name, join: card.getByRole('button', { name: 'Join', exact: true }) };
	}

	test('the username typed on the join card is the device’s describe.user, and the next join card offers it (da-xza37)', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					const first = await card(app, native);
					const user = first.card.getByLabel('Your username (optional)');
					assert.equal(await user.inputValue(), '');
					await user.fill('bea');
					await first.join.click();
					await first.card.locator('.done').waitFor();
					const list = JSON.parse((await app.run(['sync', 'chain', 'list', '--json'])).stdout);
					assert.equal(list.members.find((m) => m.this).user, 'bea');
					// In a chain now, the card offers the name that chain gives it, whatever the host's users make it.
					const again = await card(app, native, (await self(app)).label);
					assert.equal(await again.card.getByLabel('Your username (optional)').inputValue(), 'bea');
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	test('a browser joins as the name its card offers, its browser and platform, and keeps it as this device’s (da-ec397)', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					const offered = await ua(app);
					assert.match(offered, /^Chrome on \w+$/);
					const { card: c, join } = await card(app, native);
					await join.click();
					await c.locator('.done').waitFor();
					assert.equal((await self(app)).label, offered);
					assert.equal(await app.page.evaluate(() => localStorage.getItem('datum-device-name')), offered);
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	test('two browsers joining one chain, each emptying the name offered, are named apart alike on every copy: the chain assembles both (da-xijlw)', async () => {
		const native = await nativeCopy(relay);
		try {
			await twoBrowsers(async (a, b) => {
				const first = await card(a, native);
				await first.name.fill('');
				await first.join.click();
				await first.card.locator('.done').waitFor();
				// Alone on its host, a browser is its host: datum.day.
				assert.equal((await self(a)).label, 'datum.day');

				const second = await card(b, native);
				await second.name.fill('');
				await second.join.click();
				await second.card.locator('.done').waitFor();
				// Two on one host and one database: each its database and short id,
				// on every copy, once it holds both describes. The invites served
				// only the joins: native hears the describes on a run of its own,
				// and each browser the other's at a session a write of its pushes.
				native.spawn(['sync', 'run']);
				const ids = [(await self(a)).endpoint, (await self(b)).endpoint];
				const want = JSON.stringify(ids.map((id) => `datum.day (datum) ${id.slice(0, 10)}`).sort());
				const shown = async (run) =>
					JSON.stringify(
						JSON.parse((await run(['sync', 'chain', 'list', '--json'])).stdout)
							.members.map((m) => m.label)
							.filter((l) => l.startsWith('datum.day'))
							.sort()
					);
				await until(() => shown(native.run), (ls) => ls === want);
				for (const [app, field] of [[a, 'pokea'], [b, 'pokeb']]) {
					await app.run(['occur', field, '-t', '1000']);
					await until(() => shown((argv) => app.run(argv)), (ls) => ls === want);
				}
			});
		} finally {
			await native.close();
		}
	});

	test('a name typed is checked before the join, and kept as typed though a member carries it', async () => {
		const native = await nativeCopy(relay);
		try {
			assert.equal((await native.run(['sync', 'new-invite'])).code, 0);
			assert.equal((await native.run(['sync', 'chain', 'rename', 'kitchen'])).code, 0);
			await withWallClock(
				async (app) => {
					const { card: c, name, join } = await card(app, native);
					await name.fill('bell\u0007');
					await join.click();
					await until(() => app.page.locator('.failure[role=alert]').innerText(), (t) => /control character/.test(t));
					assert.equal(JSON.parse((await app.run(['sync', 'chain', 'list', '--json'])).stdout).chain, null);

					await name.fill('kitchen');
					await join.click();
					await c.locator('.done').waitFor();
					assert.equal((await self(app)).label, 'kitchen');
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});
});

describe('two browsers', () => {
	test('pair through the relay, converge, and a write in one appears in the other untouched', async () => {
		await withWallClock(
			async (a) => {
				await withWallClock(
					async (b) => {
						await a.run(['occur', 'left', '-t', '0800']);
						await b.run(['occur', 'right', '-t', '0900']);
						const ticket = await a.page.evaluate(() => window.datum.sync.offer('datum'));
						const report = await b.page.evaluate((t) => window.datum.sync.connect('datum', t), ticket);
						assert.equal(report.verified, true, JSON.stringify(report));
						assert.equal(await verifyOf(a), await verifyOf(b));
						assert.equal(await countOf(b, 'left'), 1);
						assert.equal(await countOf(a, 'right'), 1);

						// Nothing is done in `b`: `a` pushes, and `b`'s page shows it.
						await a.run(['occur', 'later', '-t', '1000']);
						await until(() => b.paneText('tail'), (text) => text.includes('later'));
						assert.equal(await verifyOf(a), await verifyOf(b));

						// Each browser counts the other among its devices online, as the Sync pane's header does (da_0qytjlc9).
						const reached = (app) => app.page.evaluate(() => Object.values(window.datum.sync.states().datum?.peers ?? {}).filter((p) => p.reach !== 'offline').length);
						for (const app of [a, b]) await until(() => reached(app), (n) => n === 1);
					},
					{ prepare: relayed(relay) }
				);
			},
			{ prepare: relayed(relay) }
		);
	});
});

// The Sync widget's two shares, each redeemed as a person would (da-ssci6):
// write access on the join card of a device that has never opened the site,
// its onboarding, and read access by a terminal's `sync chain join`. On
// chromium and on an iPhone, where datum.day's Safari users are.
describe('a share redeemed', () => {
	for (const { name, options, skip } of SHAPES)
		test(`${name}: write access on a fresh device’s join card syncs both ways; read access reads and writes nothing`, { skip }, async () => {
			const reader = await nativeCopy(relay);
			try {
				await withWallClock(
					async (a) => {
						await a.run(['occur', 'left', '-y', '-t', '0800']);
						await a.goto('/sync');
						const widget = a.page.locator(WIDGET);
						/** The join link «Add device»'s `button` offers, its panel closed again (da_jo4qko08). */
						const share = async (button) => {
							await widget.locator('.actions.add[data-db="datum"]').getByRole('button', { name: 'Add device' }).click();
							await widget.locator('dialog[data-add-device]').getByRole('button', { name: button, exact: true }).click();
							const offer = widget.locator('.offer');
							await drawn(widget, 60_000);
							const [, link] = /datum sync chain join '([^']+)'/.exec(await offer.locator('.ticket').textContent());
							await offer.getByRole('button', { name: 'Done' }).click();
							return link;
						};

						const link = await share('Read and write');
						await withWallClock(
							async (b) => {
								await b.goto(`/sync/join#${link.split('#').pop()}`);
								const card = b.page.locator('.card.join');
								await card.getByRole('button', { name: 'Join', exact: true }).click();
								await card.locator('.done').waitFor({ timeout: 60_000 });
								const db = new URL(b.page.url()).searchParams.get('db') ?? 'datum';
								await until(() => b.run(['--db', db, 'count', 'left']), (r) => r.stdout === '1', 60_000);
								await b.run(['--db', db, 'occur', 'right', '-y', '-t', '0900']);
								await until(() => countOf(a, 'right'), (n) => n === 1, 60_000);
							},
							{ prepare: relayed(relay), home: null, ...options }
						);

						const joined = await reader.run(['sync', 'chain', 'join', await share('Read only')]);
						assert.equal(joined.code, 0, joined.stderr);
						// Kept, if the page was busy: `datum sync` again, as it says, until the reader holds what b wrote.
						await until(async () => (await reader.run(['sync']), reader.count('right')), (n) => n === 1, 60_000);
						assert.equal(await reader.count('left'), 1);
						assert.notEqual((await reader.run(['occur', 'tea'])).code, 0, 'a reader writes nothing');
					},
					{ prepare: relayed(relay), ...options }
				);
			} finally {
				await reader.close();
			}
		});
});

// What the iPhone's legs cannot drive (da-ssci6): todos, so a run counts
// them apart from what ran on WebKit and from what it skipped.
describe('on an iPhone (WebKit), not driven', () => {
	for (const [what, why] of [
		['a passkey sign-in (syncaccount.test.mjs)', 'Playwright’s virtual authenticator is chromium’s (CDP WebAuthn)'],
		['«Create an account», a passkey admin and its approvals (syncactions.test.mjs, syncactions-purge.test.mjs)', 'Playwright’s virtual authenticator is chromium’s (CDP WebAuthn)'],
		['n0’s relays, their hosts ending in «.» (da-fbx2s)', 'the tests sync through a local relay: checked live after a deploy']
	])
		test(what, { todo: why });
});

// A pull down the rough patch, the swipe strip at the page's foot, runs a
// round of the open database at once (da-si4bw): what it reloaded before.
describe('a pull down the rough patch', () => {
	/**
	 * A phone with two root tabs, so the strip is drawn, and no leader's
	 * pull every 30 s: what reaches `b` then is the push of a write, or the
	 * round a pull asked for, and nothing on a timer that a slow pull could
	 * have waited for.
	 */
	const phone = {
		...PHONE,
		home: { names: ['main', 'tail'], active: 0 },
		prepare: async (context) => {
			await relayed(relay)(context);
			await context.addInitScript(() => {
				const every = window.setInterval;
				window.setInterval = (fn, ms, ...rest) => (ms === 30_000 ? 0 : every(fn, ms, ...rest));
			});
		}
	};
	/** A finger down the strip past its line, and the words its mark said there. */
	async function pull(page) {
		const strip = await page.locator('.swipe-strip').boundingBox();
		const [x, y] = [195, strip.y + strip.height / 2];
		const cdp = await page.context().newCDPSession(page);
		const at = (type, touchPoints) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints });
		await at('touchStart', [{ x, y }]);
		await at('touchMove', [{ x, y: y + 30 }]);
		await at('touchMove', [{ x, y: y + 100 }]);
		const said = await page.locator('.sync-pull').innerText();
		await at('touchEnd', []);
		await cdp.detach();
		return said;
	}
	const paused = (app) => app.page.evaluate(() => Boolean(window.datum.sync.states().datum?.paused));

	test("brings the other device's write at once, with no reload; paused it says «not syncing» and brings nothing", async () => {
		await withWallClock(
			(a) =>
				withWallClock(async (b) => {
					const ticket = await a.page.evaluate(() => window.datum.sync.offer('datum'));
					const report = await b.page.evaluate((t) => window.datum.sync.connect('datum', t), ticket);
					assert.equal(report.verified, true, JSON.stringify(report));
					await until(() => endpointOf(b), Boolean);

					// Paused, `b` refuses the push of `a`'s write.
					assert.equal((await b.run(['sync', 'pause'])).code, 0);
					await until(() => paused(b), Boolean);
					await a.run(['occur', 'pulled']);
					await until(
						() => a.page.evaluate(() => Object.values(window.datum.sync.states().datum?.peers ?? {}).some((p) => p.error)),
						Boolean
					);
					await b.page.evaluate(() => (window.__notReloaded = true));
					assert.equal(await pull(b.page), 'not syncing');
					// Not a wait for rest: nothing is meant to start, so nothing ends.
					// It is the window a wrong sync would land in, a pull that dialed
					// though paused (`syncing` in PaneFrame.svelte, `syncNow` in
					// #lib/sync.ts): about nine times what this test's last pull takes
					// to bring the write (337 ms, measured 2026-11-11).
					await b.page.waitForTimeout(3000);
					assert.equal(await countOf(b, 'pulled'), 0, 'a pull while paused synced');

					// Resumed, nothing brings it by itself: the CONTROL.
					assert.equal((await b.run(['sync', 'resume'])).code, 0);
					await until(() => paused(b), (p) => !p);
					// The same window, once resumed: the 30-s pull is off (above), so
					// nothing is meant to dial either way.
					await b.page.waitForTimeout(3000);
					assert.equal(await countOf(b, 'pulled'), 0, 'the write reached b with no pull');

					assert.equal(await pull(b.page), 'sync');
					await until(() => countOf(b, 'pulled'), (n) => n === 1);
					assert.equal(await b.page.evaluate(() => window.__notReloaded), true, 'the pull reloaded the page');
					assert.equal(await verifyOf(a), await verifyOf(b));
				}, phone),
			phone
		);
	});
});
