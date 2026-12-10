// An S3-COMPATIBLE bucket as a backup destination (da-pstzw): AWS S3,
// Cloudflare R2, Backblaze B2, Wasabi, MinIO — one client, path-style URLs
// (`<endpoint>/<bucket>/<prefix><file>`), which every one of them serves.
//
// The browser talks to the bucket itself, so the bucket must allow this
// page's origin (CORS, `corsRules`); nothing else stands between them.
// Requests are signed with SigV4 by `sigv4.ts`, on WebCrypto, held to AWS's
// published S3 vectors in `tests/s3-pure.test.mjs`.
//
// Kept free of the app — no stores, no `run` — so node can import it.

import { probe, type StepResult } from './probe.js';
import { signV4 } from './sigv4.js';

export interface S3Config {
	/** Blank for AWS: `https://s3.<region>.amazonaws.com`. */
	endpoint?: string;
	bucket?: string;
	/** Blank means `us-east-1`; R2 takes `auto`. */
	region?: string;
	prefix?: string;
	key?: string;
	secret?: string;
}

export const DEFAULT_PREFIX = 'datum-backups/';

const region = (c: S3Config) => c.region?.trim() || 'us-east-1';

export const base = (c: S3Config) =>
	`${(c.endpoint?.trim() || `https://s3.${region(c)}.amazonaws.com`).replace(/\/+$/, '')}/${encodeURIComponent(c.bucket?.trim() ?? '')}`;

export const objectUrl = (c: S3Config, file: string) =>
	`${base(c)}/${`${c.prefix ?? ''}${file}`.split('/').map(encodeURIComponent).join('/')}`;

/** A request for `url`, signed with `c`'s key — `headers` and `datetime` are for the test vectors. */
export const sign = (c: S3Config, url: string, init: { method?: string; headers?: Record<string, string>; datetime?: string } = {}) =>
	signV4({ ...init, url, key: c.key?.trim() ?? '', secret: c.secret?.trim() ?? '', region: region(c) });

/** The browser hides WHY a cross-origin request got no response. */
const CORS = 'CORS: the bucket does not allow this page — paste the CORS rules below — or the endpoint URL is wrong, or this device is offline';

/** An S3 refusal, with what it most likely means. */
export class S3Error extends Error {
	code: string;
	constructor(code: string, message: string) {
		super(message);
		this.code = code;
	}
}

/** What a failed request most likely means, in the reader's terms. */
function explain(c: S3Config, status: number, code: string, message: string): string {
	if (code === 'InvalidAccessKeyId' || code === 'SignatureDoesNotMatch')
		return `credentials: the access key id or secret is wrong (${code})`;
	if (code === 'AccessDenied') return 'credentials: the key is not allowed to do this in this bucket (AccessDenied)';
	if (code === 'NoSuchBucket') return `bucket name: there is no bucket «${c.bucket}» at this endpoint`;
	if (code === 'AuthorizationHeaderMalformed' || code === 'PermanentRedirect' || status === 301)
		return `region: the bucket is not in «${region(c)}» (${code || status})`;
	return `${status} ${code}${message ? `: ${message}` : ''}`.trim();
}

/**
 * Send one signed request; a refusal throws an `S3Error` naming its likely cause, but a status in `more.ok`. `more.fetch`
 * and `more.headers` are the sync vault's (#lib/vaultSync.ts): a fetch node can stand in for, and `If-None-Match`.
 */
export async function send(
	c: S3Config,
	method: string,
	url: string,
	body?: Uint8Array,
	more: { fetch?: typeof fetch; headers?: Record<string, string>; ok?: number[] } = {}
): Promise<Response> {
	let response: Response;
	try {
		const signed = await sign(c, url, { method, headers: more.headers });
		// Never the browser's HTTP cache: S3 sends `Last-Modified` and no
		// `Cache-Control`, so a GET is held as fresh for a tenth of the object's
		// age, and a run's re-read of the index would not see another device's put.
		response = await (more.fetch ?? fetch)(signed.url, { ...signed, body: body as BodyInit | undefined, cache: 'no-store' });
	} catch {
		throw new S3Error('', CORS);
	}
	if (response.ok || more.ok?.includes(response.status)) return response;
	const xml = await response.text();
	const tag = (name: string) => xml.match(new RegExp(`<${name}>([^<]*)</${name}>`))?.[1] ?? '';
	throw new S3Error(tag('Code'), explain(c, response.status, tag('Code'), tag('Message')));
}
/** The destination: `get`, `put`, `remove`, `size` on files under the prefix, and its devices' `folders`. */
export function s3(c: S3Config) {
	return {
		async get(file: string): Promise<Uint8Array | null> {
			try {
				return new Uint8Array(await (await send(c, 'GET', objectUrl(c, file))).arrayBuffer());
			} catch (e) {
				if (e instanceof S3Error && e.code === 'NoSuchKey') return null;
				throw e;
			}
		},
		put: async (file: string, bytes: Uint8Array) => void (await send(c, 'PUT', objectUrl(c, file), bytes)),
		remove: async (file: string) => void (await send(c, 'DELETE', objectUrl(c, file))),
		async size(file: string): Promise<number | null> {
			const length = (await send(c, 'HEAD', objectUrl(c, file))).headers.get('content-length');
			return length === null ? null : Number(length);
		},
		/** The keys under the prefix that start with `start` — the first thousand. */
		async list(start = ''): Promise<string[]> {
			const url = `${base(c)}?list-type=2&prefix=${encodeURIComponent(`${c.prefix ?? ''}${start}`)}`;
			const xml = await (await send(c, 'GET', url)).text();
			return [...xml.matchAll(/<Key>([^<]*)<\/Key>/g)].map((m) => m[1]);
		},
		/** The devices' folders under the prefix, `client-<id>/`: the bucket's common prefixes. */
		async folders(): Promise<string[]> {
			const prefix = c.prefix ?? '';
			const url = `${base(c)}?delimiter=%2F&list-type=2&prefix=${encodeURIComponent(`${prefix}client-`)}`;
			const xml = await (await send(c, 'GET', url)).text();
			return [...xml.matchAll(/<CommonPrefixes>\s*<Prefix>([^<]*)<\/Prefix>/g)].map((m) => m[1].slice(prefix.length));
		}
	};
}

/**
 * Write, list, read and delete a small probe object under the prefix —
 * everything a plan does — stopping at the first step that fails.
 * Listed by its own name, so the thousand-key page cannot leave it out.
 */
export const testConnection = (c: S3Config): Promise<StepResult[]> =>
	probe(s3(c), async (file) => (await s3(c).list(file)).includes(`${c.prefix ?? ''}${file}`));

/** The CORS rules a bucket needs for this page, in the JSON S3 and R2 take. LIST is a GET on the bucket. */
export const corsRules = (origin: string): string =>
	JSON.stringify(
		[{ AllowedOrigins: [origin], AllowedMethods: ['GET', 'HEAD', 'PUT', 'DELETE'], AllowedHeaders: ['*'], MaxAgeSeconds: 3000 }],
		null,
		2
	);
