/**
 * The sync vault's Dropbox, connected from datum.day (da-ogywr,
 * docs/sync-vault.md §3.2): the page runs PKCE with Dropbox's Allow screen,
 * which comes back to `/sync/dropbox`, exchanges the code by its own fetch
 * (tested: Dropbox answers a page's CORS, and gives a public client a refresh
 * token), and hands the grant to the CLI, which keeps it in this browser's
 * database (`sync vault keep`). The CLI here has no network, so a disconnect
 * is the page's too: `sync vault forget` hands it the grant, and it revokes.
 *
 * The app key is configuration, the app's own: `VITE_DROPBOX_APP_KEY` at the
 * build. A build with none offers no Dropbox for a new vault (da_ojulvumx).
 *
 * An S3-compatible bucket (§3.7) is connected here too, from «Add Sync
 * Vault» (da_v9x8za8k): the page lists it with the key typed, and the CLI
 * keeps it as it keeps a Dropbox grant.
 */
import { resolve } from '$app/paths';
import { cliError, run } from '#lib/run.ts';
import { vaultArgv, vaultForgetArgv, vaultGrantArgv, vaultKeepArgv, vaultPinArgv } from '#lib/calls.ts';
import { choose } from '#lib/confirm.ts';
import { Bucket, DROPBOX_API, Dropbox, ENDED, endDropbox } from '#lib/vaultSync.ts';
export const SCOPES = 'files.metadata.read files.content.read files.content.write';
/** The readers' one Allow (docs/sync-vault.md §3.3). */
const READ_SCOPES = 'files.metadata.read files.content.read';
/** The build's app key, if it names one. */
export const APP_KEY: string = import.meta.env.VITE_DROPBOX_APP_KEY ?? '';

/** What a tab keeps between leaving for the Allow screen and coming back. */
const PENDING = 'datum-dropbox-pending';
interface Pending {
	db: string;
	appKey: string;
	verifier: string;
	state: string;
	/** The readers' grant, beside the one kept. */
	read?: boolean;
}

/** The store `sync vault --json` says this database keeps, never its secret. */
export interface Vault {
	store: string | null;
	account_id?: string;
	/** The app it was connected with, whose key is public: the next Allow asks by it. */
	client_id?: string;
	connected?: string;
	endpoint?: string;
	bucket?: string;
	prefix?: string | null;
	/** What its last pass waits on, in the CLI's words (da_0p5824qz). */
	waits?: string[] | null;
	/** Whether that is a locked chain's pin, which a passkey approves. */
	approve?: boolean;
	/** Whether that is the account's door, which a passkey opens (da_qq995hf3). */
	passkey?: boolean;
	/** Why its last exchange failed, until one is done. */
	error?: string | null;
	/** This device can disconnect the vault for every device (da_7qwl86wl): a full member. */
	full?: boolean;
	/** The chain has readers, and no read-only grant for them. */
	read_wanted?: boolean;
}

/** What the vault is, by its store's kind, as the CLI's `sync vault` says it (da_71y0a87k). */
export function vaultIs(v: Vault): string {
	if (v.store === 's3') return `S3 bucket ${v.bucket}`;
	// No account id: Dropbox's is an opaque one, never shown (da_dd64pysd).
	return v.store === 'dropbox' ? 'Dropbox' : (v.store ?? '');
}

const b64url = (bytes: Uint8Array): string => btoa(String.fromCharCode(...bytes)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const random = (n: number): string => b64url(crypto.getRandomValues(new Uint8Array(n)));

/** S256: the verifier's SHA-256, base64url with no padding (the CLI's `challenge`). */
export async function challenge(verifier: string): Promise<string> {
	return b64url(new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(verifier))));
}

/** Where the Allow screen sends the person back: registered with the app exactly. */
export const redirectUri = (): string => `${location.origin}${resolve('/sync/dropbox')}`;

/** Leave for Dropbox's Allow screen, to connect `db`'s vault with the app `appKey`; `read`, its readers. */
export async function connectDropbox(db: string, appKey: string, read = false): Promise<void> {
	const pending: Pending = { db, appKey: appKey.trim(), verifier: random(48), state: random(16), read };
	sessionStorage.setItem(PENDING, JSON.stringify(pending));
	const q = new URLSearchParams({
		client_id: pending.appKey,
		response_type: 'code',
		code_challenge: await challenge(pending.verifier),
		code_challenge_method: 'S256',
		token_access_type: 'offline',
		scope: read ? READ_SCOPES : SCOPES,
		redirect_uri: redirectUri(),
		state: pending.state
	});
	location.assign(`https://www.dropbox.com/oauth2/authorize?${q}`);
}

/** The database a return from the Allow screen is for, if this tab left for one. */
export function pendingDb(): string | null {
	try {
		return (JSON.parse(sessionStorage.getItem(PENDING) ?? 'null') as Pending | null)?.db ?? null;
	} catch {
		return null;
	}
}

/**
 * The Allow screen's answer (`/sync/dropbox?code=…&state=…`, or `?error=…`),
 * exchanged and kept: what to say. Its state must be the one this tab sent.
 */
export async function finishDropbox(search: string, asking?: () => void): Promise<string> {
	const q = new URLSearchParams(search);
	const raw = sessionStorage.getItem(PENDING);
	sessionStorage.removeItem(PENDING);
	const pending = raw ? (JSON.parse(raw) as Pending) : null;
	// The state first: an answer this tab did not ask for says so, whatever else it says.
	if (!pending || q.get('state') !== pending.state) throw new Error('This Dropbox answer is not for a connect this tab started: nothing connected.');
	if (q.get('error')) throw new Error(`Dropbox said ${q.get('error_description') || q.get('error')}: nothing connected.`);
	const code = q.get('code');
	if (!code) throw new Error('Dropbox sent no code: nothing connected.');
	const token = await fetch(`${DROPBOX_API}/oauth2/token`, {
		method: 'POST',
		body: new URLSearchParams({
			grant_type: 'authorization_code',
			code,
			code_verifier: pending.verifier,
			client_id: pending.appKey,
			redirect_uri: redirectUri()
		})
	});
	const got = await token.json().catch(() => ({}));
	if (!token.ok || !got.refresh_token) throw new Error(`Dropbox refused the code (${got.error_description ?? got.error ?? token.status}): connect again.`);
	const grant = { store: 'dropbox', client_id: pending.appKey, refresh_token: got.refresh_token, account_id: got.account_id ?? '', scope: got.scope ?? SCOPES };
	if (!pending.read) return keep(pending.db, grant, asking);
	const kept = await run(['--db', pending.db, ...vaultKeepArgv()], JSON.stringify({ ...grant, access: 'read' }));
	if (kept.code === 0) return 'The readers of this chain reach the vault now, once each has synced with this device.';
	await revoke(grant).catch(() => {});
	throw cliError(kept.stderr);
}

/** What «Add Sync Vault» takes for a bucket: the key's secret typed, never stored by the page. */
export interface S3Typed {
	endpoint: string;
	region: string;
	bucket: string;
	prefix: string;
	access_key_id: string;
	secret_access_key: string;
}

/** AWS's region from its endpoint, else `auto`, R2's: the CLI's `region_of`. */
export function regionOf(endpoint: string): string {
	const host = endpoint.trim().split('://').at(-1)?.replace(/\/+$/, '') ?? '';
	if (host === 's3.amazonaws.com') return 'us-east-1';
	return host.match(/^s3\.([^.]+)\.amazonaws\.com$/)?.[1] ?? 'auto';
}

/** Connect `db`'s vault to a bucket: kept once the key lists it, as `datum sync vault connect s3` does. What to say. */
export async function connectS3(db: string, typed: S3Typed, asking?: () => void): Promise<string> {
	const grant = { store: 's3', ...typed, region: typed.region.trim() || regionOf(typed.endpoint) };
	// Plain http carries a signed request in the clear: only to this machine, as the CLI's `Grant::new` says, and said before one is sent.
	const host = typed.endpoint.trim().match(/^http:\/\/(\[::1\]|[^/:]+)/)?.[1];
	if (!/^https:\/\//.test(typed.endpoint.trim()) && !['localhost', '127.0.0.1', '[::1]'].includes(host ?? ''))
		throw new Error(`The endpoint must be https (plain http only to localhost): ${typed.endpoint}`);
	// Throws unless the key lists the bucket: nothing is kept that cannot.
	await new Bucket(grant, { run, fetch: (...a) => fetch(...a) }).list();
	return keep(db, grant, asking);
}

/**
 * A locked chain's vault pin, an admin's act: approved with the passkey as any sync act (da_3jzb5m1x), nothing asked
 * where none is wanted. What the CLI says of the names key; throws the refusal.
 */
export async function approvePin(db: string, asking?: () => void): Promise<string> {
	const { syncAct } = await import('./syncView.js');
	let pinned = await syncAct(db, vaultPinArgv(), undefined, undefined, asking);
	// Approved, `pin` again: what printed was `sync approve`'s, and the pin's own keep of the names key had not run.
	if (pinned.code === 0) pinned = await run(['--db', db, ...vaultPinArgv()]);
	if (pinned.code !== 0) throw cliError(pinned.stderr);
	return pinned.stdout.trim();
}

/** What the page says while the passkey is asked to add a vault to a locked chain (da_dd64pysd). */
export const SIGNING = 'Sign with your passkey to add this vault to your chain, so your other devices find it.';
/** What it says where that signing was cancelled or refused: the vault's row offers it again. */
export const UNSIGNED = 'Vault connected on this device only. Sign later to share it with your devices.';

/**
 * Keep `grant` as `db`'s store, the one it replaces forgotten, and ended where it is a Dropbox grant: what to say
 * beyond the vault's own line, which says it is connected and what it waits for (da_dd64pysd). The one it replaced is
 * kept again where the CLI refuses this, and a Dropbox grant it refuses ended there (da_g6w2otr6).
 */
async function keep(db: string, grant: Record<string, string>, asking?: () => void): Promise<string> {
	const before = await forgetVault(db);
	const put = (g: object) => run(['--db', db, ...vaultKeepArgv()], JSON.stringify(g));
	let kept = await put(grant);
	if (kept.code === 0 && JSON.parse(kept.stdout).unused) {
		// The chain's devices share one already: it goes on, unless it is dead.
		if (await works(db)) {
			await revoke(grant as unknown as Grant).catch(() => {});
			return 'Connected with the access your other devices share: the one you just allowed is not kept.';
		}
		kept = await put({ ...grant, dead: true });
	}
	if (kept.code !== 0) {
		if (before) await run(['--db', db, ...vaultKeepArgv()], JSON.stringify(before));
		// Refused: the grant Dropbox just gave is ended, never left alive and kept nowhere, as the CLI's connect does.
		const refused = cliError(kept.stderr);
		if (grant.store !== 'dropbox') throw refused;
		const unended = await revoke(grant as unknown as Grant).then(
			() => null,
			(e: Error) => e.message
		);
		if (unended) throw new Error(`${refused.message}, and the grant Dropbox just gave could not be ended (${unended}): Disconnect in Dropbox’s Connected apps ends every grant.`);
		throw new Error(`${refused.message}: nothing connected, and the grant Dropbox just gave is ended.`);
	}
	const said = await approvePin(db, asking).then(
		() => '',
		() => `${UNSIGNED} `
	);
	if (before?.store === 's3' && before.access_key_id !== grant.access_key_id)
		return `${said}The S3 key it replaces, ${before.access_key_id} for bucket ${before.bucket}, goes on working at the provider: delete it there.`;
	// The grant it replaces ends, so none is left alive and unkept; where it could not, the page says so, as the CLI does.
	if (before?.store === 'dropbox' && !before.shared && before.refresh_token !== grant.refresh_token) {
		const unended = await revoke(before).then(
			() => null,
			(e: Error) => e.message
		);
		if (unended) return `${said}The grant it replaces could not be ended (${unended}): Disconnect in Dropbox’s Connected apps ends every grant.`;
	}
	return said;
}

/** The store `db` keeps. */
export async function readVault(db: string): Promise<Vault> {
	const r = await run(['--db', db, ...vaultArgv()]);
	if (r.code !== 0) throw cliError(r.stderr);
	return JSON.parse(r.stdout) as Vault;
}

interface Grant {
	store: string;
	client_id: string;
	refresh_token: string;
	access_key_id?: string;
	bucket?: string;
	/** The chain's other devices go on with it. */
	shared?: boolean;
	/** Every grant to its vault, to be ended with it. */
	end?: Grant[];
}

/** Forget `db`'s grant: what it was, for the page to revoke. */
async function forgetVault(db: string, everywhere = false): Promise<Grant | null> {
	const r = await run(['--db', db, ...vaultForgetArgv(everywhere)]);
	if (r.code !== 0) throw cliError(r.stderr);
	return JSON.parse(r.stdout) as Grant | null;
}

const revoke = (grant: Grant): Promise<void> => endDropbox(grant, (...a) => fetch(...a));

/** Whether the grant `db` keeps still opens Dropbox: not once Dropbox says it ended. */
async function works(db: string): Promise<boolean> {
	const io = { run, fetch: (...a: Parameters<typeof fetch>) => fetch(...a) };
	const kept = JSON.parse((await run(['--db', db, ...vaultGrantArgv()])).stdout);
	return new Dropbox(kept, io).list().then(
		() => true,
		(e: Error) => e.message !== ENDED
	);
}

/**
 * Whether an expel disconnects the vault for every device too (docs/sync-vault.md §3.5), asked where one of `dbs`
 * keeps a vault whose access every device shares: the databases to disconnect, or null for a cancel.
 */
export async function alsoDisconnect(label: string, dbs: string[]): Promise<string[] | null> {
	const vaults = await Promise.all(dbs.map((db) => readVault(db).catch(() => null)));
	const shared = dbs.filter((_, i) => vaults[i]?.full && ['dropbox', 'onedrive'].includes(vaults[i]?.store ?? ''));
	if (!shared.length) return [];
	const also = 'disconnect the vault';
	const picked = await choose(
		`Also disconnect the vault, for every device? Yes, unless ${label} is wiped or in your hands. It reads nothing new either way, but until then it can delete and overwrite the vault’s files. You connect the vault once more afterwards.`,
		[also, 'keep it connected'],
		'cancel',
		'run'
	);
	return picked === null ? null : picked === also ? shared : [];
}

/**
 * What an expel's `stdout` says of the vault grant of a person the chain was shared with (da_31jt4m03): it goes on, or
 * what ends it. Where their vault is `cut` for every device, only a key that its provider alone ends is left to say.
 */
export const theirGrant = (stdout: string, cut = false): string =>
	stdout
		.split('\n')
		.filter((l) => (cut ? /^@.*'s own S3 key, / : /^@.*'s own /).test(l))
		.join('\n');

/** Disconnect the vault of each of `dbs` for every device: what to do then. */
export async function disconnectAll(dbs: string[]): Promise<string> {
	const stores = [];
	for (const db of dbs) stores.push(await disconnectStore(db, true));
	if (!stores.length) return '';
	const remove = stores.includes('onedrive') ? 'Remove datum from your Microsoft account’s apps, at account.live.com/consent/Manage: that ends every device’s access. Then connect' : 'The vault is disconnected for every device. Connect';
	return `${remove} it once, here or on another full device, and keep that device open until your others have synced.`;
}

/**
 * Forget `db`'s grant, a Dropbox one no other device holds, or `everywhere` each one to its vault, ended there; kept
 * again if Dropbox could not be told. Any other store's key is only forgotten. The store it was.
 */
export async function disconnectStore(db: string, everywhere = false): Promise<string | undefined> {
	const grant = await forgetVault(db, everywhere);
	if (grant?.store !== 'dropbox' || grant.shared) return grant?.store;
	try {
		for (const g of grant.end ?? [grant]) await revoke(g);
		return grant.store;
	} catch (e) {
		const rekept = await run(['--db', db, ...vaultKeepArgv()], JSON.stringify(grant));
		if (rekept.code !== 0)
			throw new Error(`${(e as Error).message}, and the grant could not be kept again (${cliError(rekept.stderr).message}): Disconnect in Dropbox’s Connected apps ends it.`);
		throw new Error(`${(e as Error).message}, so the grant is kept: try again.`);
	}
}
