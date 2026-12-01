// `signedBy` (da-h7z1i), in node: a passkey admin's key accepts an assertion this tab asked for, once, and
// refuses one made for a challenge it never asked (stored, sent, replayed), a create, and another key's.
// `signIn` asks a stand-in authenticator, so the challenge is the tab's own. syncaccount.test.mjs signs in
// with a virtual passkey in the app.

import test, { describe } from 'node:test';
import assert from 'node:assert/strict';
import { resolveLibAsSource } from './support/libhook.mjs';

resolveLibAsSource();
const { signedBy, signIn } = await import('../src/lib/passkey.ts');

const { subtle } = crypto;
const b64url = (b) => Buffer.from(b).toString('base64url');
const bytes = (b) => new Uint8Array(b);

/** WebAuthn's ES256 signature is DER; WebCrypto signs r ‖ s. */
function der(rs) {
	const int = (v) => {
		let i = 0;
		while (i < v.length - 1 && v[i] === 0) i++;
		v = v.subarray(i);
		return v[0] & 0x80 ? [0x02, v.length + 1, 0, ...v] : [0x02, v.length, ...v];
	};
	const body = [...int(rs.subarray(0, 32)), ...int(rs.subarray(32))];
	return bytes([0x30, body.length, ...body]);
}

const KINDS = {
	eddsa: { gen: { name: 'Ed25519' }, sign: { name: 'Ed25519' }, wire: (s) => s },
	es256: { gen: { name: 'ECDSA', namedCurve: 'P-256' }, sign: { name: 'ECDSA', hash: 'SHA-256' }, wire: der }
};

/** A passkey: its admin key, and an assertion over clientData of `type` and `challenge` as an authenticator makes one. */
async function passkey(kind) {
	const k = KINDS[kind];
	const pair = await subtle.generateKey(k.gen, true, ['sign', 'verify']);
	const key = `${kind}:${b64url(await subtle.exportKey('raw', pair.publicKey))}`;
	const assertion = async (challenge, type = 'webauthn.get') => {
		const auth = bytes(37).fill(7);
		const client = new TextEncoder().encode(JSON.stringify({ type, challenge: b64url(challenge), origin: 'https://datum.day' }));
		const data = bytes([...auth, ...bytes(await subtle.digest('SHA-256', client))]);
		const sig = k.wire(bytes(await subtle.sign(k.sign, pair.privateKey, data)));
		return { auth, client, sig, id: bytes(16).buffer };
	};
	return { key, assertion };
}

/** `signIn`, `pk` answering this tab's `navigator.credentials.get` with an assertion of `type`: its proof. */
async function signedIn(pk, type) {
	const answer = async ({ publicKey }) => {
		const a = await pk.assertion(publicKey.challenge, type);
		const response = { authenticatorData: a.auth.buffer, clientDataJSON: a.client.buffer, signature: a.sig.buffer };
		return { rawId: a.id, response, getClientExtensionResults: () => ({ prf: { results: { first: bytes(32) } } }) };
	};
	Object.defineProperty(globalThis, 'navigator', { value: { credentials: { get: answer } }, configurable: true });
	return (await signIn()).proof;
}

for (const kind of Object.keys(KINDS))
	describe(`signedBy, ${kind}`, () => {
		test('accepts the assertion this tab asked for, once', async () => {
			const pk = await passkey(kind);
			const proof = await signedIn(pk);
			assert.equal(await signedBy(pk.key, proof), true);
			assert.equal(await signedBy(pk.key, proof), false, 'the same proof a second time');
		});

		test('refuses an assertion the key signed for a challenge this tab never asked', async () => {
			const pk = await passkey(kind);
			await signedIn(pk); // a challenge asked and pending: still not this proof's
			assert.equal(await signedBy(pk.key, await pk.assertion(crypto.getRandomValues(bytes(32)))), false);
		});

		test('refuses a signed create, its type not webauthn.get', async () => {
			const pk = await passkey(kind);
			assert.equal(await signedBy(pk.key, await signedIn(pk, 'webauthn.create')), false);
		});

		test('refuses an assertion another key signed, and the key that signed it still takes it', async () => {
			const pk = await passkey(kind);
			const proof = await signedIn(pk);
			assert.equal(await signedBy((await passkey(kind)).key, proof), false);
			assert.equal(await signedBy(pk.key, proof), true);
		});
	});
