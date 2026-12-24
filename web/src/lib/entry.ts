// The entry modal's reading of the CLI (da_0ruluai2): what each version of an
// entry's history changed, and the one `update` its edits save as. Pure, so
// node tests it as it is.

/** One version of `history <hid> --json`, newest first. */
export interface Version {
	version: number;
	hid: string;
	kind: string;
	time: string;
	raw: string | null;
	author?: string | null;
	effect: { create?: Record<string, unknown>; set?: Record<string, unknown>; unset?: string[] } | null;
}

/** One line of what a version changed: a key, its value before where it had one, and after, or `gone` where it was taken out. */
export interface Change {
	key: string;
	from?: unknown;
	to?: unknown;
	gone?: boolean;
}

/** Bookkeeping every write moves, which says nothing a reader changed. */
const STAMPS = new Set(['content_hash', 'modify_time']);

/** A version's writes, each key to its value (undefined where taken out): a create's state and data, an update's sets and unsets. */
function writes(v: Version): [string, unknown][] {
	const e = v.effect ?? {};
	if (e.create) {
		const data = (e.create.data ?? {}) as Record<string, unknown>;
		return [...(e.create.state == null ? [] : [['state', e.create.state] as [string, unknown]]), ...Object.entries(data)];
	}
	const named = (k: string) => k.replace(/^data\./, '');
	return [
		...Object.entries(e.set ?? {})
			.filter(([k]) => !STAMPS.has(k))
			.map(([k, to]): [string, unknown] => [named(k), to]),
		...(e.unset ?? []).map((k): [string, unknown] => [named(k), undefined])
	];
}

/**
 * What each version changed, folded oldest to newest so a key's value
 * before is known: `cups: 2 → 3`, not a new `cups: 3`. Keyed by version;
 * `versions` in any order, as `history --json` gives them newest first.
 */
export function trail(versions: Version[]): Map<number, Change[]> {
	const held = new Map<string, unknown>();
	const out = new Map<number, Change[]>();
	for (const v of [...versions].sort((a, b) => a.version - b.version)) {
		if (v.effect?.create) held.clear();
		out.set(
			v.version,
			writes(v).map(([key, to]) => {
				const had = held.has(key);
				const from = held.get(key);
				if (to === undefined) held.delete(key);
				else held.set(key, to);
				return to === undefined ? { key, from, gone: true } : had ? { key, from, to } : { key, to };
			})
		);
	}
	return out;
}

/** A value as a line types it: a string bare, anything else as JSON. */
export const typed = (value: unknown): string => (typeof value === 'string' ? value : JSON.stringify(value));

/**
 * The state and data entries hold, as one update's start: each key any of
 * them has, '' where they do not all hold the one value (da_kxl8p21r).
 */
export function shared(entries: { state: unknown; data: Record<string, unknown> | null }[]): Record<string, unknown> {
	const all = entries.map((e): Record<string, unknown> => ({ ...(e.state == null ? {} : { state: e.state }), ...e.data }));
	const same = (k: string) => all.every((a) => k in a && typed(a[k]) === typed(all[0][k]));
	return Object.fromEntries(Object.keys(Object.assign({}, ...all)).map((k) => [k, same(k) ? all[0][k] : '']));
}

/**
 * The edits as ONE `update`: each key whose text changed, `key=` for one
 * taken out, `state=` where the state did. Null where nothing changed.
 */
export function updateArgv(hids: string, before: Record<string, unknown>, after: Record<string, string>): string[] | null {
	const set = Object.entries(after)
		.filter(([k, v]) => k && (!(k in before) || typed(before[k]) !== v))
		.map(([k, v]) => `${k}=${v}`);
	const gone = Object.keys(before)
		.filter((k) => !(k in after))
		.map((k) => `${k}=`);
	return set.length + gone.length ? ['update', hids, ...set, ...gone] : null;
}
