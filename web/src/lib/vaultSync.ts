/**
 * The sync vault, from datum.day's sync leader (da-zi3ix, docs/sync-vault.md
 * §1.6): the page does the HTTP, to Dropbox's app folder or an S3-compatible
 * bucket (§3.7, da_v9x8za8k), and the CLI does
 * the rest — which names it wants, opening and applying them
 * (`sync vault apply`), and the bundles to put (`sync vault push --stdout`) —
 * so the bundle format lives in Rust alone. A pull before a push, as natively.
 *
 * `run` and `fetch` are passed in, so node drives it against the real CLI and
 * a store of its own (`tests/vaultsync-pure.test.mjs`).
 */
import { base, objectUrl, send, type S3Config } from './s3.js';
import { vaultApplyArgv, vaultGrantArgv, vaultPushArgv, type VaultApplied, type VaultGrant, type VaultPushed } from './calls.js';

export const DROPBOX_API = 'https://api.dropboxapi.com';
export const DROPBOX_CONTENT = 'https://content.dropboxapi.com';

/** How a command runs, and how the page reaches the network. */
export interface VaultIo {
	run: (argv: string[], stdin?: string) => Promise<{ code: number; stdout: string; stderr: string }>;
	fetch: typeof fetch;
}

/** How many times one pull asks the CLI which names it wants: a round of it may want more. */
const ASKS = 6;

const bytesToBase64 = (bytes: Uint8Array): string => {
	let s = '';
	for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
	return btoa(s);
};
const base64ToBytes = (b64: string): Uint8Array => Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));

/** A Dropbox refusal's `error_summary` (`path/conflict/file/..`), or ''. */
const summaryOf = async (r: Response): Promise<string> => ((await r.json().catch(() => ({}))).error_summary as string) ?? '';
/** Whether a summary names `what`, as `failed` in the CLI's `dropbox.rs` reads it. */
const says = (summary: string, ...what: string[]): boolean => summary.split('/').some((part) => what.includes(part));
/** A refusal the exchange fails on, in the CLI's words where it has some. */
const refused = (what: string, status: number, summary: string): Error =>
	new Error(says(summary, 'insufficient_space') ? 'the Dropbox is full: free some space in it, and the vault goes on' : `Dropbox ${what}: ${status} ${summary}`.trim());

/** A store's three calls the exchange makes: names relative to the vault, and a put that never overwrites. */
interface Store {
	/** The names its last listing said were deleted, where the store shows them (docs/sync-vault.md §2.3). */
	deleted?: string[];
	list(): Promise<string[]>;
	get(name: string): Promise<Uint8Array | null>;
	put(name: string, bytes: Uint8Array): Promise<void>;
}

/** The CLI's words for it (`VaultError::Revoked`), as a page says them. */
export const ENDED =
	'the vault’s grant has ended, as it does when the vault is disconnected: connect it once more on one full device of yours, and keep that device, or its datum.day tab, open while this one syncs once';

/** Dropbox's app folder under one grant: list, get and put, as the CLI's `DropboxStore` does. */
export class Dropbox implements Store {
	deleted: string[] = [];
	private token: string | null = null;
	private grant: VaultGrant;
	private io: VaultIo;
	constructor(grant: VaultGrant, io: VaultIo) {
		this.grant = grant;
		this.io = io;
	}

	private async access(): Promise<string> {
		if (this.token) return this.token;
		const r = await this.io.fetch(`${DROPBOX_API}/oauth2/token`, {
			method: 'POST',
			body: new URLSearchParams({ grant_type: 'refresh_token', refresh_token: this.grant.refresh_token ?? '', client_id: this.grant.client_id ?? '' })
		});
		const got = await r.json().catch(() => ({}));
		if (got.error === 'invalid_grant') throw new Error(ENDED);
		if (!r.ok || !got.access_token) throw new Error(`Dropbox refused the grant (${got.error ?? r.status}): connect the vault again`);
		return (this.token = got.access_token as string);
	}

	private async rpc(path: string, arg: unknown): Promise<Record<string, unknown>> {
		const r = await this.io.fetch(`${DROPBOX_API}/2/${path}`, {
			method: 'POST',
			headers: { Authorization: `Bearer ${await this.access()}`, 'Content-Type': 'application/json' },
			body: JSON.stringify(arg)
		});
		// A 409 is no empty folder: read as one, `pull` would forget every name it had seen (da_ns2ot0ni).
		if (!r.ok) throw refused(path, r.status, await summaryOf(r));
		return r.json();
	}

	/** Every file's name, relative to the app folder. */
	async list(): Promise<string[]> {
		const names: string[] = [];
		this.deleted = [];
		let page = await this.rpc('files/list_folder', { path: '', recursive: true, include_deleted: true });
		for (;;) {
			for (const e of page.entries as { '.tag': string; path_display: string }[]) {
				const to = { file: names, deleted: this.deleted }[e['.tag']];
				to?.push(e.path_display.replace(/^\//, ''));
			}
			if (!page.has_more) return names;
			page = await this.rpc('files/list_folder/continue', { cursor: page.cursor });
		}
	}

	private async content(path: string, arg: unknown, body?: Uint8Array): Promise<Response> {
		return this.io.fetch(`${DROPBOX_CONTENT}/2/${path}`, {
			method: 'POST',
			headers: { Authorization: `Bearer ${await this.access()}`, 'Dropbox-API-Arg': JSON.stringify(arg), ...(body ? { 'Content-Type': 'application/octet-stream' } : {}) },
			body: body as BodyInit | undefined
		});
	}

	async get(name: string): Promise<Uint8Array | null> {
		const r = await this.content('files/download', { path: `/${name}` });
		if (!r.ok) {
			const summary = await summaryOf(r);
			if (r.status === 409 && says(summary, 'not_found', 'not_file')) return null;
			throw refused(`download ${name}`, r.status, summary);
		}
		return new Uint8Array(await r.arrayBuffer());
	}

	/** Put `bytes` as `name`, never over a file there: Dropbox's `add`, no rename; its 409 `conflict` a name held, any other a failure. */
	async put(name: string, bytes: Uint8Array): Promise<void> {
		const r = await this.content('files/upload', { path: `/${name}`, mode: 'add', autorename: false, mute: true }, bytes);
		if (r.ok) return;
		const summary = await summaryOf(r);
		if (r.status !== 409 || !says(summary, 'conflict')) throw refused(`upload ${name}`, r.status, summary);
	}
}

/** An S3-compatible bucket under one key, the vault its prefix: as the CLI's `S3Store` does (§3.7). */
export class Bucket implements Store {
	private c: S3Config;
	private io: VaultIo;
	constructor(grant: VaultGrant, io: VaultIo) {
		const prefix = (grant.prefix ?? '').replace(/^\/+|\/+$/g, '');
		this.c = { endpoint: grant.endpoint, region: grant.region, bucket: grant.bucket, prefix: prefix && `${prefix}/`, key: grant.access_key_id, secret: grant.secret_access_key };
		this.io = io;
	}

	/** ListObjectsV2 under the prefix, page by page. */
	async list(): Promise<string[]> {
		const names: string[] = [];
		const prefix = this.c.prefix ?? '';
		let token = '';
		for (;;) {
			const q = new URLSearchParams({ 'list-type': '2', prefix, ...(token ? { 'continuation-token': token } : {}) });
			const xml = await (await send(this.c, 'GET', `${base(this.c)}?${q}`, undefined, { fetch: this.io.fetch })).text();
			// A 200 that is no listing (a proxy's page) would read as an empty vault: a failure instead.
			if (!xml.includes('<ListBucketResult')) throw new Error(`the bucket answered its listing with no ListBucketResult: ${xml.slice(0, 80)}`);
			for (const [, key] of xml.matchAll(/<Key>([^<]*)<\/Key>/g)) names.push(unxml(key).slice(prefix.length));
			token = unxml(xml.match(/<NextContinuationToken>([^<]*)</)?.[1] ?? '');
			if (!/<IsTruncated>true</.test(xml) || !token) return names;
		}
	}

	async get(name: string): Promise<Uint8Array | null> {
		const r = await send(this.c, 'GET', objectUrl(this.c, name), undefined, { fetch: this.io.fetch, ok: [404] });
		return r.status === 404 ? null : new Uint8Array(await r.arrayBuffer());
	}

	/**
	 * Put `bytes` as `name`, never over an object there: `If-None-Match: *`, its 412 a name held, as Dropbox's 409 is.
	 * S3's 409 is a conflicting upload, tried once more as AWS says; a second fails the push, to be tried at the next.
	 */
	async put(name: string, bytes: Uint8Array): Promise<void> {
		const put = () => send(this.c, 'PUT', objectUrl(this.c, name), bytes, { fetch: this.io.fetch, headers: { 'if-none-match': '*' }, ok: [409, 412] });
		if ((await put()).status === 409 && (await put()).status === 409) throw new Error(`S3 upload ${name}: 409, twice`);
	}
}

/** XML's five escapes, as a key or token is listed. */
const XML: Record<string, string> = { lt: '<', gt: '>', quot: '"', apos: "'", amp: '&' };
const unxml = (s: string): string => s.replace(/&(lt|gt|quot|apos|amp);/g, (_, e: string) => XML[e]);

/** The store `grant` reaches, or none where the page reaches no such store. */
function vaultStore(grant: VaultGrant | null, io: VaultIo): Store | null {
	if (grant?.store === 'dropbox') return new Dropbox(grant, io);
	if (grant?.store === 's3') return new Bucket(grant, io);
	return null;
}

/**
 * End `grant` at Dropbox: a fresh access token, and its revoke, which ends
 * the refresh token too. One Dropbox already ended (`invalid_grant`, as after
 * a disconnect in Dropbox's settings) counts as done (§3.5).
 */
export async function endDropbox(grant: VaultGrant, ask: typeof fetch): Promise<void> {
	const fresh = await ask(`${DROPBOX_API}/oauth2/token`, {
		method: 'POST',
		body: new URLSearchParams({ grant_type: 'refresh_token', refresh_token: grant.refresh_token ?? '', client_id: grant.client_id ?? '' })
	});
	const got = await fresh.json().catch(() => ({}));
	if (got.error === 'invalid_grant') return;
	if (!fresh.ok || !got.access_token) throw new Error(`Dropbox could not be told (${got.error ?? fresh.status})`);
	const ended = await ask(`${DROPBOX_API}/2/auth/token/revoke`, { method: 'POST', headers: { Authorization: `Bearer ${got.access_token}` } });
	if (!ended.ok && ended.status !== 401) throw new Error(`Dropbox could not be told (${ended.status})`);
}

/**
 * Pull `db`'s vault, then push to it: nothing where it keeps no grant to a
 * store the page reaches. What the push put, by name.
 */
export async function exchangeVault(db: string, io: VaultIo): Promise<string[]> {
	const cli = async <T>(argv: string[], stdin?: string): Promise<T> => {
		const r = await io.run(['--db', db, ...argv], stdin);
		if (r.code !== 0) throw new Error(r.stderr.trim() || `datum ${argv.join(' ')} failed`);
		return JSON.parse(r.stdout) as T;
	};
	const box = vaultStore(await cli<VaultGrant | null>(vaultGrantArgv()), io);
	if (!box) return [];
	const listing = await box.list();
	const { deleted } = box;
	const got: Record<string, string> = {};
	for (let ask = 0; ask < ASKS; ask++) {
		const want = (await cli<VaultApplied>(vaultApplyArgv(), JSON.stringify({ listing, deleted, got }))).want.filter((n) => !(n in got));
		if (!want.length) break;
		for (const name of want) {
			const bytes = await box.get(name);
			// Deleted since it was listed: as if never listed.
			if (bytes) got[name] = bytesToBase64(bytes);
			else if (listing.includes(name)) listing.splice(listing.indexOf(name), 1);
		}
		if (ask === ASKS - 1) console.warn(`sync vault ${db}: still wants ${want.length} bundle(s) after ${ASKS} asks: the next exchange reads on`);
	}
	const pushed = await cli<VaultPushed>(vaultPushArgv(), JSON.stringify({ listing, deleted, got }));
	for (const { name, bytes } of pushed.put) await box.put(name, base64ToBytes(bytes));
	return pushed.put.map((p) => p.name);
}
