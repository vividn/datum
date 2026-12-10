/**
 * The sync vault, from datum.day's sync leader (da-zi3ix, docs/sync-vault.md
 * §1.6): the page does the HTTP, to Dropbox's app folder, and the CLI does
 * the rest — which names it wants, opening and applying them
 * (`sync vault apply`), and the bundles to put (`sync vault push --stdout`) —
 * so the bundle format lives in Rust alone. A pull before a push, as natively.
 *
 * `run` and `fetch` are passed in, so node drives it against the real CLI and
 * a Dropbox of its own (`tests/vaultsync-pure.test.mjs`).
 */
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

/** Dropbox's app folder under one grant: list, get and put, as the CLI's `DropboxStore` does. */
class Dropbox {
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
		if (!r.ok || !got.access_token) throw new Error(`Dropbox refused the grant (${got.error ?? r.status}): connect the vault again`);
		return (this.token = got.access_token as string);
	}

	private async rpc(path: string, arg: unknown): Promise<Record<string, unknown>> {
		const r = await this.io.fetch(`${DROPBOX_API}/2/${path}`, {
			method: 'POST',
			headers: { Authorization: `Bearer ${await this.access()}`, 'Content-Type': 'application/json' },
			body: JSON.stringify(arg)
		});
		if (r.status === 409 && path === 'files/list_folder') return { entries: [], has_more: false };
		if (!r.ok) throw new Error(`Dropbox ${path}: ${r.status}`);
		return r.json();
	}

	/** Every file's name, relative to the app folder. */
	async list(): Promise<string[]> {
		const names: string[] = [];
		let page = await this.rpc('files/list_folder', { path: '', recursive: true });
		for (;;) {
			for (const e of page.entries as { '.tag': string; path_display: string }[]) if (e['.tag'] === 'file') names.push(e.path_display.replace(/^\//, ''));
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
		if (r.status === 409) return null;
		if (!r.ok) throw new Error(`Dropbox download ${name}: ${r.status}`);
		return new Uint8Array(await r.arrayBuffer());
	}

	/** Put `bytes` as `name`, never over a file there: Dropbox's `add`, no rename. */
	async put(name: string, bytes: Uint8Array): Promise<void> {
		const r = await this.content('files/upload', { path: `/${name}`, mode: 'add', autorename: false, mute: true }, bytes);
		if (!r.ok && r.status !== 409) throw new Error(`Dropbox upload ${name}: ${r.status}`);
	}
}

/**
 * Pull `db`'s vault, then push to it: nothing where it keeps no Dropbox
 * grant. What the push put, by name.
 */
export async function exchangeVault(db: string, io: VaultIo): Promise<string[]> {
	const cli = async <T>(argv: string[], stdin?: string): Promise<T> => {
		const r = await io.run(['--db', db, ...argv], stdin);
		if (r.code !== 0) throw new Error(r.stderr.trim() || `datum ${argv.join(' ')} failed`);
		return JSON.parse(r.stdout) as T;
	};
	const grant = await cli<VaultGrant | null>(vaultGrantArgv());
	if (grant?.store !== 'dropbox') return [];
	const box = new Dropbox(grant, io);
	const listing = await box.list();
	const got: Record<string, string> = {};
	for (let ask = 0; ask < ASKS; ask++) {
		const want = (await cli<VaultApplied>(vaultApplyArgv(), JSON.stringify({ listing, got }))).want.filter((n) => !(n in got));
		if (!want.length) break;
		for (const name of want) {
			const bytes = await box.get(name);
			// Deleted since it was listed: as if never listed.
			if (bytes) got[name] = bytesToBase64(bytes);
			else if (listing.includes(name)) listing.splice(listing.indexOf(name), 1);
		}
		if (ask === ASKS - 1) console.warn(`sync vault ${db}: still wants ${want.length} bundle(s) after ${ASKS} asks: the next exchange reads on`);
	}
	const pushed = await cli<VaultPushed>(vaultPushArgv(), JSON.stringify({ listing, got }));
	for (const { name, bytes } of pushed.put) await box.put(name, base64ToBytes(bytes));
	return pushed.put.map((p) => p.name);
}
