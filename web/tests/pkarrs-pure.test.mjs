// The account record on datum's own pkarr relay and n0's (da-7rvvleun): put
// on each, best effort, and read from each, the newest winning; with either
// unreachable the other serves. Each relay a stand-in behind a stubbed fetch.

import test from 'node:test';
import assert from 'node:assert/strict';
import { generateKeyPairSync, sign } from 'node:crypto';
import { resolveLibAsSource } from './support/libhook.mjs';

resolveLibAsSource();
const DAY = 86_400_000;
const OURS = 'http://ours.test/pkarr';
const N0 = 'http://n0.test/pkarr';
globalThis.localStorage = { getItem: (k) => (k === 'datum.pkarrRelay' ? `${OURS}#365,${N0}` : null) };
const { relayRecord, putRecord } = await import('../src/lib/sync.ts');

/** Relays as maps of name to body, `down` those that answer nothing. */
function relays(down = []) {
	const held = { [OURS]: new Map(), [N0]: new Map() };
	globalThis.fetch = async (url, init) => {
		const relay = Object.keys(held).find((r) => url.startsWith(r));
		if (down.includes(relay)) throw new TypeError('fetch failed');
		const name = url.split('/').pop();
		if (init?.method === 'PUT') return held[relay].set(name, Buffer.from(init.body)) && new Response(null, { status: 200 });
		const body = held[relay].get(name);
		return body ? new Response(body) : new Response(null, { status: 404 });
	};
	return held;
}

const { publicKey, privateKey } = generateKeyPairSync('ed25519');
/** The key's name, z-base-32, as a relay's path ends in it. */
const K = (() => {
	const raw = Buffer.from(publicKey.export({ format: 'jwk' }).x, 'base64url');
	const bits = [...raw].map((b) => b.toString(2).padStart(8, '0')).join('').padEnd(260, '0');
	return bits.match(/.{5}/g).map((b) => 'ybndrfg8ejkmcpqxot1uwisza345h769'[parseInt(b, 2)]).join('');
})();
/** A relay body the key signed at `ms` (BEP44: `sig ‖ seq ‖ packet`); `forged`, its signature zeroed. */
const body = (ms, packet = 'ab', forged = false) => {
	const seq = BigInt(ms) * 1000n;
	const p = Buffer.from(packet, 'hex');
	const sig = forged ? Buffer.alloc(64) : sign(null, Buffer.concat([Buffer.from(`3:seqi${seq}e1:v${p.length}:`), p]), privateKey);
	return sig.toString('hex') + seq.toString(16).padStart(16, '0') + packet;
};
const hex = (b) => b.toString('hex');
const now = 1_800_000_000_000;

test('put on both, it lapses a year on, and is read back from ours', async () => {
	const held = relays();
	assert.equal(await putRecord(K, body(now)), now + 365 * DAY);
	assert.equal(hex(held[OURS].get(K)), body(now));
	assert.equal(hex(held[N0].get(K)), body(now));
	assert.deepEqual(await relayRecord(K), { held: body(now), keptMs: 365 * DAY });
});

test('with ours unreachable, n0’s takes it and serves it, a week on', async () => {
	const held = relays([OURS]);
	assert.equal(await putRecord(K, body(now)), now + 7 * DAY);
	assert.equal(held[OURS].size, 0);
	assert.deepEqual(await relayRecord(K), { held: body(now), keptMs: 7 * DAY });
});

test('with n0’s unreachable, ours takes it and serves it', async () => {
	relays([N0]);
	assert.equal(await putRecord(K, body(now)), now + 365 * DAY);
	assert.deepEqual(await relayRecord(K), { held: body(now), keptMs: 365 * DAY });
});

test('the newer the key signed is read, whichever relay holds it; none held is null; none answering throws', async () => {
	const held = relays();
	held[OURS].set(K, Buffer.from(body(now - DAY, 'aa'), 'hex'));
	held[N0].set(K, Buffer.from(body(now, 'bb'), 'hex'));
	assert.deepEqual(await relayRecord(K), { held: body(now, 'bb'), keptMs: 7 * DAY });
	// One the key did not sign ranks last, however late its time.
	held[OURS].set(K, Buffer.from(body(now + 300 * DAY, 'cc', true), 'hex'));
	assert.deepEqual(await relayRecord(K), { held: body(now, 'bb'), keptMs: 7 * DAY });
	assert.equal(await relayRecord('other'), null);
	relays([OURS, N0]);
	await assert.rejects(relayRecord(K));
	await assert.rejects(putRecord(K, body(now)), /could not be published \(no relay answered\)/);
});
