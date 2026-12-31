// datum.day syncs with a native copy (da-6kpj5): the page's endpoint and
// `datum` itself, through a local relay. Split from sync.test.mjs, whose
// groups together ran near the runner's 300-s per-file cap (da-oiurn).
//
// Every copy here is real: the browser's is the wire crate in the sync
// worker with the CLI as its store, a native one is `datum` itself, and the
// relay is iroh's. What a test asserts is what the copies HOLD — their
// `sync pipe verify` hashes and their entries — never what the page says it did.

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, readlinkSync } from 'node:fs';
import { createPrivateKey, createPublicKey } from 'node:crypto';
import { startApp, stopApp } from './support/app.mjs';
import { countOf, leadsOf, nativeCopy, pairWith, relayed, startRelay, verifyOf, withWallClock } from './support/sync.mjs';
import { until } from './support/until.mjs';
import { unfold } from './support/bar.mjs';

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

/**
 * An init script: count the leader's pushes — its `sync pipe vector` reads;
 * the sync worker's session asks its own as `sync --as …` — and its dials, at
 * the workers' doors, with the pull's 30-s tick taken away so that only
 * writes push.
 */
function countPushes() {
	window.__pushes = { push: 0, dial: 0 };
	const vector = (argv) => argv.slice(-3).join(' ') === 'sync pipe vector';
	const post = Worker.prototype.postMessage;
	Worker.prototype.postMessage = function (m, ...rest) {
		if (m?.op === 'dial') window.__pushes.dial++;
		if (m?.op === 'cli' && vector(m.argv)) window.__pushes.push++;
		return post.call(this, m, ...rest);
	};
	// 30000 is `PULL_MS` in src/lib/sync.ts: a tick this misses dials with no
	// write, which is what `dial` would count.
	const every = window.setInterval;
	window.setInterval = (f, ms, ...a) => (ms === 30000 ? 0 : every(f, ms, ...a));
}

/** The origin of `field`'s newest entry's latest op, as the copy `run` runs on holds it. */
async function originOf(run, field) {
	const { rows } = JSON.parse((await run(['tail', field, '--show', 'json'])).stdout);
	const versions = JSON.parse((await run(['history', rows.at(-1).hid, '--show', 'json'])).stdout);
	return versions[0].origin;
}

/** `app`'s push counts once they and its peers' sessions have stood still for a second. */
async function settled(app) {
	const read = () =>
		app.page.evaluate(() =>
			// A dial still waiting for an answer is `trying`, not online (da-6boja).
			JSON.stringify([window.__pushes, Object.values(window.datum.sync.states().datum?.peers ?? {}).map((p) => (p.trying ? 'trying' : p.reach))])
		);
	let last = await read();
	for (let i = 0; i < 30; i++) {
		await new Promise((r) => setTimeout(r, 1000));
		const now = await read();
		if (now === last && !now.includes('"online"') && !now.includes('"trying"')) return JSON.parse(now)[0];
		last = now;
	}
	throw new Error(`never settled; last saw: ${last}`);
}

describe('a relay with a token, as relay.datum.day is', () => {
	for (const [name, brings] of [
		['carries a sync between copies whose relay URL brings it', true],
		['refuses copies whose URL does not', false]
	])
		test(name, async () => {
			const ours = await startRelay(undefined, 'letmein');
			const at = brings ? ours : { url: ours.url.split('?')[0] };
			const native = await nativeCopy(at);
			try {
				assert.equal((await native.run(['occur', 'tea', '-t', '0800'])).code, 0);
				await withWallClock(
					async (app) => {
						// Refused, it still joins, and waits for the other to come online.
						await pairWith(app, native);
						assert.equal(await countOf(app, 'tea'), brings ? 1 : 0);
					},
					{ prepare: relayed(at) }
				);
			} finally {
				await native.close();
				await ours.stop();
			}
		});
});

/** The local addresses process `pid` holds UDP on, as `/proc/net/udp` spells them: hex, by 32-bit word. */
function udpOf(pid) {
	const held = new Set(
		readdirSync(`/proc/${pid}/fd`).map((fd) => {
			try {
				return readlinkSync(`/proc/${pid}/fd/${fd}`);
			} catch {
				return null; // closed since it was listed
			}
		})
	);
	return ['udp', 'udp6'].flatMap((f) =>
		readFileSync(`/proc/net/${f}`, 'utf8')
			.trim()
			.split('\n')
			.slice(1)
			.map((line) => line.trim().split(/\s+/))
			.filter((c) => held.has(`socket:[${c[9]}]`))
			.map((c) => c[1].split(':')[0])
	);
}

describe('datum.day and a native copy', () => {
	// Every address is reachable from outside on a machine with no firewall (da_i4fug3am).
	test('a native copy on the relay listens on loopback alone', { skip: process.platform !== 'linux' && 'reads /proc' }, async () => {
		const native = await nativeCopy(relay);
		try {
			const serving = native.spawn(['sync', 'chain', 'invite']);
			// Read all the while it starts: iroh's search for a router held a socket for its first second alone.
			const seen = new Set();
			const joinable = () => (udpOf(serving.child.pid).forEach((a) => seen.add(a)), serving.stdout.includes('chain join'));
			await until(joinable, Boolean);
			for (let i = 0; i < 20; i++, await new Promise((r) => setTimeout(r, 50))) joinable();
			assert.deepEqual([...seen], ['0100007F']);
		} finally {
			await native.close();
		}
	});

	test('pair through the relay and converge', async () => {
		const native = await nativeCopy(relay);
		try {
			assert.equal((await native.run(['occur', 'tea', '-t', '0800'])).code, 0);
			await withWallClock(
				async (app) => {
					await app.run(['occur', 'coffee', '-t', '0900']);
					const report = await pairWith(app, native);
					assert.equal(report.verified, true, JSON.stringify(report));
					assert.equal(await native.verify(), await verifyOf(app));
					assert.equal(await countOf(app, 'tea'), 1);
					assert.equal(await native.count('coffee'), 1);
					// Each op names who and what signed it, read on the other copy
					// (da-zjc9w): the page's says datum.day, with no user or host,
					// which a page cannot know; the native one's says datum.
					const web = await originOf(native.run, 'coffee');
					assert.equal(web.program, 'datum.day', JSON.stringify(web));
					assert.equal(web.user, undefined, JSON.stringify(web));
					assert.equal(web.host, undefined, JSON.stringify(web));
					assert.ok(web.installation && web.version, JSON.stringify(web));
					const cli = await originOf((argv) => app.run(argv), 'tea');
					assert.equal(cli.program, 'datum', JSON.stringify(cli));
					assert.ok(cli.host && cli.installation && cli.version, JSON.stringify(cli));
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	// vividn, 2026-11-10: «It should just add the keys and be done. And then
	// start syncing once both devices are online» (da-4qpwf). The inviter's
	// invite ends before the page joins, so only its `sync run`, started
	// after, can admit the page: at the leader's pull, with nothing more asked.
	test('a join with the inviter offline returns at once, waits, and syncs once the inviter is up (da-4qpwf)', async () => {
		const native = await nativeCopy(relay);
		try {
			assert.equal((await native.run(['occur', 'tea', '-t', '0800'])).code, 0);
			const inviting = native.spawn(['sync', 'chain', 'invite']);
			const [, ticket] = await until(() => /datum sync chain join '([^']+)'/.exec(inviting.stdout), Boolean);
			const gone = new Promise((r) => inviting.child.on('exit', r));
			inviting.child.kill();
			await gone;
			await withWallClock(
				async (app) => {
					const began = Date.now();
					const report = await app.page.evaluate((t) => window.datum.sync.connect('datum', t), ticket);
					assert.equal(report.pending, true, JSON.stringify(report));
					// The inviter as its link names it, which the join's words say.
					assert.ok(report.label, JSON.stringify(report));
					// One try, a few seconds at the ticket's one address: no wait on a member.
					assert.ok(Date.now() - began < 20000, `${Date.now() - began} ms`);
					const listed = JSON.parse((await app.run(['sync', 'chain', 'list', '--json'])).stdout);
					assert.ok(listed.pending_join && !listed.pending_join.refused, JSON.stringify(listed));
					assert.equal(listed.chain, null);
					assert.equal(await countOf(app, 'tea'), 0);
					native.spawn(['sync', 'run']);
					await until(() => countOf(app, 'tea'), (n) => n === 1, 75000);
					const joined = JSON.parse((await app.run(['sync', 'chain', 'list', '--json'])).stdout);
					assert.ok(joined.chain && !joined.pending_join, JSON.stringify(joined));
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	// vividn, 2026-11-05: «type sync right now in the web opens the sync pane.
	// It should instead do `sync run`» (da-5lpeg). The native copy serves an
	// invite, which dials nobody, so what it wrote reaches the page only by
	// the page's own dial.
	test('a typed bare `sync` syncs with each member now, says how each went, and opens nothing (da-5lpeg)', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					// Paired by an invite that has ended: one at work holds the database (da-apd52).
					const pairing = native.spawn(['sync', 'chain', 'invite']);
					const ended = new Promise((r) => pairing.child.on('exit', r));
					const [, ticket] = await until(() => /datum sync chain join '([^']+)'/.exec(pairing.stdout), Boolean);
					await app.page.evaluate((t) => window.datum.sync.connect('datum', t), ticket);
					await ended;
					const { label } = JSON.parse((await native.run(['sync', 'status', '--json'])).stdout).this;
					assert.equal((await native.run(['occur', 'pulled', '-t', '1000'])).code, 0);
					// Serving once it prints its link: dialed before, it refuses the connection.
					const serving = native.spawn(['sync', 'chain', 'invite']);
					await until(() => serving.stdout + serving.stderr, (out) => /datum sync chain join '|Error/.test(out));
					assert.match(serving.stdout, /datum sync chain join '/, serving.stderr);
					assert.equal(await countOf(app, 'pulled'), 0);
					await app.submit('sync');
					const said = await until(() => app.stdouts(), (s) => s.at(-1)?.includes(`${label}: sent`));
					const named = label.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
					assert.match(said.at(-1), new RegExp(`^syncing with ${named}\\n${named}: sent \\d+(?: \\([^)]*\\))?, got [1-9]\\d*, conflicts 0, verify ok$`));
					assert.equal(await countOf(app, 'pulled'), 1);
					assert.equal(await app.page.locator('.host[data-widget="sync"]').count(), 0);
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	test('the page answers a native copy\'s `sync diff`: what it holds of each entry that differs, and nothing moves (da-n0ruf)', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					await app.run(['occur', 'coffee', '-t', '0900']);
					await pairWith(app, native);
					const web = (await endpointOf(app)).slice(0, 12);
					// The invite's own process may still hold the native copy's key for a moment.
					const same = await until(() => native.run(['sync', 'diff', web, '--json']), (r) => r.code === 0);
					const alike = JSON.parse(same.stdout);
					assert.deepEqual(alike.differ, [], same.stdout);
					assert.ok(alike.compared > 0, same.stdout);

					// From here neither serves the other: the native copy runs nothing, so
					// the page's push finds no one, and each keeps an entry of its own.
					assert.equal((await native.run(['occur', 'tea', '-t', '0800'])).code, 0);
					await app.run(['occur', 'juice', '-t', '1000']);
					const held = await verifyOf(app);
					const differ = await native.run(['sync', 'diff', web, '--json']);
					assert.equal(differ.code, 0, differ.stderr);
					// Each entry and the spec its log declared, by its field.
					const all = JSON.parse(differ.stdout).differ;
					const found = Object.fromEntries(all.map((d) => [d.slug.split(':')[0], d]));
					assert.equal(all.length, 4, differ.stdout);
					assert.deepEqual(Object.keys(found).sort(), ['juice', 'spec', 'tea']);
					assert.equal(found.tea.there.row, null, differ.stdout);
					assert.deepEqual(found.tea.there.ops, [], differ.stdout);
					assert.equal(found.tea.here.ops[0].kind, 'create', differ.stdout);
					assert.equal(found.juice.here.row, null, differ.stdout);
					assert.equal(found.juice.there.row.field, 'juice', differ.stdout);
					assert.equal(found.juice.there.ops[0].kind, 'create', differ.stdout);
					assert.equal(await verifyOf(app), held);
					// Answering was no session: the page still says the last one verified.
					const status = JSON.parse((await app.run(['sync', 'status', '--json'])).stdout);
					assert.equal(status.members[0].last_verify.match, true, JSON.stringify(status));
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	test('a page holding entries is refused a reader invite, by count, and joins nothing (da-tti3w)', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					await app.run(['occur', 'coffee', '-t', '0900']);
					await app.run(['occur', 'coffee', '-t', '1000']);
					const serving = native.spawn(['sync', 'chain', 'invite', '--reader']);
					const said = await until(() => /datum sync chain join '([^']+)'/.exec(serving.stdout), Boolean);
					const refused = await app.page.evaluate(
						(t) => window.datum.sync.connect('datum', t).then(
							() => 'joined',
							(e) => String(e?.message ?? e)
						),
						said[1]
					);
					// Refused by count: the 2 entries it holds.
					assert.match(refused, /\b2 entries\b/);
					assert.equal(JSON.parse((await app.run(['sync', 'status', '--json'])).stdout).chain, null);
					assert.equal(await countOf(app, 'coffee'), 2);
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	// A CLI run the database worker failed (a trap, its death) was answered
	// to no one, and the session waited on it for good (da-16qzm).
	test('a session whose CLI run fails ends with its error, not waiting for good (da-16qzm)', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					const serving = native.spawn(['sync', 'chain', 'invite']);
					const said = await until(() => /datum sync chain join '([^']+)'/.exec(serving.stdout), Boolean);
					await app.page.evaluate(() => localStorage.setItem('datum.syncFailVerify', ''));
					const ended = await app.page.evaluate(
						(t) =>
							Promise.race([
								window.datum.sync.connect('datum', t).then(
									() => 'joined',
									(e) => String(e?.message ?? e)
								),
								new Promise((r) => setTimeout(() => r('still waiting'), 20000))
							]),
						said[1]
					);
					assert.match(ended, /failed by datum\.syncFailVerify/);
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	test('one write is one push: what a session itself writes pushes nothing (da-df6cb)', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					await pairWith(app, native);
					native.spawn(['sync', 'run']);
					const before = await settled(app);
					await app.run(['occur', 'once', '-t', '1000']);
					await until(() => native.count('once'), (n) => n === 1);
					const after = await settled(app);
					// The write's push dials the peer once. The session's own writes —
					// its handshake, the `record-session` at its end — were heard as
					// writes too, each a push, while the dial was still open.
					assert.deepEqual({ push: after.push - before.push, dial: after.dial - before.dial }, { push: 1, dial: 1 });
				},
				{ prepare: async (context) => (await relayed(relay)(context), context.addInitScript(countPushes)) }
			);
		} finally {
			await native.close();
		}
	});

	// The native copy applies slowly, so the page, its first round applied,
	// waits a round on it: the purge lands there. A session that went on took
	// the whole chain back, as a copy in no chain does.
	test('a purge between an open session\'s rounds leaves the database empty (da-otz0d)', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					await pairWith(app, native);
					await app.run(['occur', 'tea', '-t', '0900']);
					assert.equal((await native.run(['occur', 'juice', '-t', '1000'])).code, 0);
					const runs = native.spawn(['sync', 'run'], { DATUM_SYNC_TEST_APPLY_DELAY_MS: '2000' });
					await until(() => countOf(app, 'juice'), (n) => n === 1);
					assert.equal((await app.run(['db', 'purge', '--leave', '--force', '--yes'])).code, 0);

					// Its session with the page over, one way or the other: a line past «is up».
					await until(() => native.count('tea'), (n) => n === 1);
					await until(() => (runs.stdout + runs.stderr).trim().split('\n'), (lines) => lines.length > 1);
					assert.equal(await countOf(app, 'juice'), 0);
					assert.equal((await app.run(['sync', 'pipe', 'ops'])).stdout, '');
					assert.notEqual((await app.run(['sync', 'chain', 'list'])).code, 0);
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	// The views follow the apply, not the verify after it, which hashes every
	// row on both sides: seconds on a big history, the stale picture an
	// opened page showed until it was over. Held here, it never is: held
	// before `sync run` starts, so no session after the pairing ends. Which
	// side dials is a race (the run steps aside while the invite is still at
	// work), so the witness is `lastSeen`, which a session ending sets
	// either way (da-h8n4e).
	test('what a peer sends is on the leading tab once it applies, before its session verifies (da-ajk4z)', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					await pairWith(app, native);
					const seen = () => app.page.evaluate(() => Object.values(window.datum.sync.states().datum.peers).map((p) => p.lastSeen));
					await app.page.evaluate(() => localStorage.setItem('datum.syncHoldVerify', ''));
					const paired = await seen();
					assert.equal(paired.filter(Number.isFinite).length, 1, 'the pairing was seen');
					native.spawn(['sync', 'run']);
					assert.equal((await native.run(['occur', 'arrived'])).code, 0);
					await until(() => app.paneText('tail'), (text) => text.includes('arrived'));
					// A verify not held ends its session within the second.
					await new Promise((r) => setTimeout(r, 1000));
					assert.deepEqual(await seen(), paired, 'the session ended: its verify was not held');
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	test('closing the tab stops its endpoint; reopened, it resumes and takes what was written meanwhile', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					await pairWith(app, native);
					const before = await endpointOf(app);
					await app.page.close();
					// Nobody answers for the page's key now: a dial fails. (Before
					// `sync run`, which would be a second endpoint on the native key.)
					// Offline, its words under `-v` (da-a4fxr): the only member, so
					// nothing synced and it fails (da-9d6uy).
					// `close()` resolves before the tab's sync worker is gone: a dial that
					// reaches its endpoint meanwhile is answered by the QUIC handshake and
					// never by the session, and times out, an error and no offline
					// (da-dtn0p). So it dials again until the endpoint has gone.
					const now = await until(
						() => native.run(['sync', '-v'], '', { DATUM_SYNC_TIMEOUT_S: '3' }),
						(r) => /: offline\b/.test(r.stdout)
					);
					assert.notEqual(now.code, 0, now.stdout);
					// The state and when it was last seen, then `-v`'s words: what runs the other copy's sync.
					assert.match(now.stdout, /: offline\b.*\b\d\d:\d\d\b/);
					assert.match(now.stdout, /`datum sync daemon status`/);

					assert.equal((await native.run(['occur', 'meanwhile', '-t', '1000'])).code, 0);
					native.spawn(['sync', 'run']);
					const back = await app.newTab();
					await until(() => leadsOf(back), (l) => l.includes('datum'));
					// The same copy, so the same key: a CLI process of its own does not mint one.
					assert.equal(await until(() => endpointOf(back), Boolean), before);
					await until(() => countOf(back, 'meanwhile'), (n) => n === 1);
					// And its own writes go out again.
					await back.run(['occur', 'reopened', '-t', '1100']);
					await until(() => native.count('reopened'), (n) => n === 1);
					await until(async () => [await native.verify(), await verifyOf(back)], ([a, b]) => a === b);
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	// A session the peer dialed and the page serves is as open as one the
	// page dialed: the peer is online while it lasts (da-eglw0). Its verify
	// held, it lasts; with the pull's tick taken away, the page dials
	// nothing, so the session is the served one. A write here meanwhile
	// pushes to no peer whose session the page serves: its vector is known
	// only once that session ends (da-398aw).
	test('a peer whose session the page serves is online while it lasts (da-eglw0)', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					await pairWith(app, native);
					const { dial } = await settled(app);
					await app.page.evaluate(() => localStorage.setItem('datum.syncHoldVerify', ''));
					native.spawn(['sync', 'run']);
					assert.equal((await native.run(['occur', 'arrived'])).code, 0);
					await until(() => app.paneText('tail'), (text) => text.includes('arrived'));
					const reach = await app.page.evaluate(() => Object.values(window.datum.sync.states().datum.peers).map((p) => p.reach));
					assert.deepEqual(reach, ['online']);
					const { push } = await app.page.evaluate(() => window.__pushes);
					await app.run(['occur', 'meanwhile']);
					await until(() => app.page.evaluate(() => window.__pushes.push), (n) => n > push);
					// A dial follows the push's vector read within milliseconds.
					await new Promise((r) => setTimeout(r, 1000));
					assert.equal(await app.page.evaluate(() => window.__pushes.dial), dial, 'the page dialed: not a served session');
				},
				{ prepare: async (context) => (await relayed(relay)(context), context.addInitScript(countPushes)) }
			);
		} finally {
			await native.close();
		}
	});

	// vividn, 2026-12-07: «`sync` by itself does nothing, nothing appears in the
	// output», and `sync -v` said «not in this build» (da_n1n0lfj4). A session
	// the native copy dialed is held at its apply, so the page's `sync` gives
	// way to it (da-221fe): what it waits for shows while it waits, and `-v`
	// goes to the page's sync and keeps those lines in its answer.
	test('a typed `sync -v` says what it waits for while a peer\'s session is held, then how it went (da_n1n0lfj4)', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					await pairWith(app, native);
					const { label } = JSON.parse((await native.run(['sync', 'status', '--json'])).stdout).this;
					await app.page.evaluate(() => localStorage.setItem('datum.syncGateApplyAfter', '0'));
					native.spawn(['sync', 'run']);
					assert.equal((await native.run(['occur', 'held'])).code, 0);
					const reach = () => app.page.evaluate(() => Object.values(window.datum.sync.states().datum.peers).map((p) => p.reach));
					await until(reach, (r) => r[0] === 'online');
					// What it waits for is said in the output, which every load starts closed (da_u6ng35af).
					await unfold(app.page);
					const input = app.page.locator('.prompt-bar input');
					await input.fill('sync -v');
					await input.press('Enter');
					const progress = app.page.locator('.prompt-bar .progress');
					// Which wait it is depends on who dialed first: the page's own dial held at
					// its apply («dialing …; applying 0 of 2 ops»), or given way to the native's.
					await until(() => progress.allInnerTexts(), (t) => t.some((l) => /^(waiting for |dialing )/.test(l)));
					await app.page.evaluate(() => localStorage.removeItem('datum.syncGateApplyAfter'));
					const said = await until(() => app.stdouts(), (s) => s.at(-1)?.includes(`${label}: sent`));
					assert.ok(said.at(-1).startsWith(`syncing with ${label}\n`), said.at(-1));
					assert.match(said.at(-1), /\n(waiting for |dialing )/);
					assert.doesNotMatch(said.at(-1), /not in this build/);
					assert.equal(await progress.count(), 0, 'the progress line goes with the answer');
					assert.equal(await countOf(app, 'held'), 1);
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	// An agent with no daemon runs each `datum sync` as a process of its own,
	// which dials and serves nothing (da-jr2gp). The page dials it at every
	// write and pull, and a dial to a copy that is not there waits its whole
	// limit: crossed with the agent's own dial, the page's went on as the lower
	// endpoint id, and refused the agent's as «in a session with this copy
	// already», at every sync. Not reached, the page's gives way.
	test('a native copy with no daemon syncs while the page is still dialing it, every time (da-jr2gp)', async () => {
		let native;
		try {
			await withWallClock(
				async (app) => {
					// The endpoint id is the Ed25519 public key of `sync endpoint-key`'s secret, in hex.
					const idOf = async (run) => {
						const seed = Buffer.from((await run(['sync', 'endpoint-key'])).stdout.trim(), 'hex');
						const der = Buffer.concat([Buffer.from('302e020100300506032b657004220420', 'hex'), seed]);
						const key = createPublicKey(createPrivateKey({ key: der, format: 'der', type: 'pkcs8' }));
						return key.export({ format: 'der', type: 'spki' }).subarray(-32).toString('hex');
					};
					const page = await idOf(app.run);
					// The page's dial goes on against a copy whose id is above its own.
					for (;;) {
						native = await nativeCopy(relay);
						if ((await idOf(native.run)) > page) break;
						await native.close();
					}
					const serving = native.spawn(['sync', 'chain', 'invite']);
					const said = await until(() => /datum sync chain join '([^']+)'/.exec(serving.stdout), Boolean);
					assert.equal((await app.page.evaluate((t) => window.datum.sync.connect('datum', t), said[1])).verified, true);
					assert.equal(await endpointOf(app), page);
					// Redeemed, the invite ends: nothing serves the native copy now.
					await until(() => serving.child.exitCode ?? serving.child.signalCode, (c) => c !== null);
					const trying = () => app.page.evaluate(() => Object.values(window.datum.sync.states().datum.peers).some((p) => p.trying));
					for (const n of [1, 2]) {
						// A write here dials the native copy, which nothing answers.
						await app.run(['occur', `page${n}`]);
						await until(trying, Boolean);
						assert.equal((await native.run(['occur', `agent${n}`])).code, 0);
						const synced = await native.run(['sync']);
						assert.equal(synced.code, 0, synced.stdout + synced.stderr);
						assert.equal(await native.count(`page${n}`), 1);
						await until(() => countOf(app, `agent${n}`), (c) => c === 1);
					}
				},
				{ syncTimeout: 30, prepare: async (context) => (await relayed(relay)(context), context.addInitScript(countPushes)) }
			);
		} finally {
			await native?.close();
		}
	});

	// The page's own vault pull redraws it, as a session's apply does: the
	// agent's entry reaches it through the vault alone, the native copy
	// serving nothing, and its listing held until the tail drew without it
	// (da_0ln86829). The bucket is the context's routes, from one map.
	test('what the page pulls from its vault shows on it without a reload (da_0ln86829)', async () => {
		const native = await nativeCopy(relay);
		const vault = new Map();
		let held = null;
		const cors = { 'access-control-allow-origin': '*', 'access-control-allow-headers': '*', 'access-control-allow-methods': 'GET, PUT, HEAD' };
		const bucket = async (context) => {
			await relayed(relay)(context);
			await context.route('http://127.0.0.1:9/**', async (route) => {
				const req = route.request();
				if (req.method() === 'OPTIONS') return route.fulfill({ status: 204, headers: cors });
				const u = new URL(req.url());
				const key = decodeURIComponent(u.pathname.slice('/vault/'.length));
				if (req.method() === 'PUT') return vault.set(key, req.postDataBuffer()), route.fulfill({ status: 200, headers: cors });
				if (u.searchParams.get('list-type') === '2') {
					if (held) await held.released;
					const keys = [...vault.keys()].map((k) => `<Contents><Key>${k}</Key></Contents>`).join('');
					return route.fulfill({ status: 200, headers: cors, body: `<ListBucketResult><IsTruncated>false</IsTruncated>${keys}</ListBucketResult>` });
				}
				return vault.has(key) ? route.fulfill({ status: 200, headers: cors, body: vault.get(key) }) : route.fulfill({ status: 404, headers: cors });
			});
		};
		const grant = JSON.stringify({ store: 's3', endpoint: 'http://127.0.0.1:9', region: 'auto', bucket: 'vault', prefix: '', access_key_id: 'AKID', secret_access_key: 'S' });
		try {
			await withWallClock(
				async (app) => {
					await pairWith(app, native);
					// The native copy makes the names key, and one session carries it to the page.
					assert.equal((await native.run(['sync', 'vault', 'keep'], grant)).code, 0);
					await native.run(['sync']);
					assert.equal((await native.run(['occur', 'agent'])).code, 0);
					const { put } = JSON.parse((await native.run(['sync', 'vault', 'push', '--stdout'], JSON.stringify({ listing: [], got: {} }))).stdout);
					assert.ok(put.length);
					for (const { name, bytes } of put) vault.set(name, Buffer.from(bytes, 'base64'));
					held = {};
					held.released = new Promise((r) => (held.release = r));
					await until(() => app.run(['sync', 'vault', 'keep'], grant), (r) => r.code === 0);
					await until(() => app.paneText('tail'), (text) => text !== undefined && text.length > 0);
					assert.doesNotMatch(await app.paneText('tail'), /agent/);
					held.release();
					// Pulled into the page's database first, then drawn: the redraw is what is tested.
					await until(() => countOf(app, 'agent'), (n) => n === 1);
					await until(() => app.paneText('tail'), (text) => text.includes('agent'));
				},
				{ prepare: bucket }
			);
		} finally {
			await native.close();
		}
	});
});
