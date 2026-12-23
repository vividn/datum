// A field's four pages as views over its ONE spec (da_4v2q53wd): which keys each shows, so which of the spec's
// versions are the page's own, and the `setup F` that puts one page back as a version left it.
//
// vividn, 2026-12-22: «each page can have it's own versioning system that let's you explore how it has changed
// reliably», and of a change made outside the pages: «maybe we put a warning in the version explorer that a given
// change "also changes appearance"». Color and symbol are on two pages, so a key may be: a page's history is what
// touched any key it shows, and a revert there writes back every one of them.
//
// Pure, as track.ts is.

import type { SpecVersion } from './calls.js';
import { changeArgv, type Label, type Spec, type Subfield } from './track.js';

export type Page = 'basics' | 'appearance' | 'data' | 'aliases';

/** Every key a spec stores (`FieldSpec`, datum-core), and the pages that show it; `calls-pure.test.mjs` holds it to the struct's. */
export const SHOWN_ON: Record<string, Page[]> = {
	field: ['basics'],
	verb: ['basics'],
	declared: ['basics'],
	description: ['basics'],
	tags: ['basics'],
	color: ['basics', 'appearance'],
	symbol: ['basics', 'appearance'],
	icon: ['basics', 'appearance'],
	allowed_states: ['appearance'],
	archived: ['appearance'],
	never_false: ['appearance'],
	state_colors: ['appearance'],
	state_descriptions: ['appearance'],
	state_symbols: ['appearance'],
	state_lookup_field: ['appearance'],
	symbol_by: ['appearance'],
	symbol_scale: ['appearance'],
	symbol_aspect: ['appearance'],
	labels: ['appearance'],
	render: ['appearance'],
	y: ['appearance'],
	height: ['appearance'],
	z_index: ['appearance'],
	anchorable: ['appearance'],
	relative_to: ['appearance'],
	anchor_pos_ratio: ['appearance'],
	anchor_size_ratio: ['appearance'],
	id_template: ['data'],
	id_keys: ['data'],
	data_keys: ['data'],
	subfields: ['data'],
	assign: ['data'],
	id_assign: ['data'],
	state_keys: ['data'],
	state_assign: ['data'],
	remainder: ['data'],
	string_remainder: ['data'],
	comment_remainder: ['data'],
	conflict: ['data'],
	key_conflict: ['data'],
	only_listed_keys: ['data'],
	only_listed_states: ['data'],
	auto_setup: ['data'],
	no_autoalias: ['aliases'],
	takes_words: ['aliases']
};

/** The names an old op still says a key by, which the CLI reads as the new. */
const OLD: Record<string, string> = {
	default_verb: 'verb',
	strict: 'only_listed_keys',
	glyph: 'symbol',
	state_glyphs: 'state_symbols',
	glyph_by: 'symbol_by',
	glyph_scale: 'symbol_scale',
	glyph_aspect: 'symbol_aspect',
	key_above: 'labels',
	key_below: 'labels'
};

/** Whether `page` shows `key`. A record's (`add`) Appearance and Data are one page: FieldForm.svelte draws its data keys with its appearance (da-eh4dl). */
const shows = (page: Page, key: string, verb: string): boolean =>
	SHOWN_ON[key]?.some((p) => p === page || (verb === 'add' && page !== 'basics' && page !== 'aliases' && (p === 'appearance' || p === 'data'))) ?? false;

/** Nothing set: false too, but where false is what was said, a field hidden or a template's `--auto-setup false`. */
const empty = (k: string, v: unknown) => v == null || (v === false && k !== 'render' && k !== 'auto_setup') || (typeof v === 'object' && !Object.keys(v).length);

/** The spec's keys `v` wrote; its first version, those it gave a value. */
export function touched({ effect }: SpecVersion): string[] {
	const made = effect?.create?.data as Record<string, unknown> | undefined;
	const keys = made
		? Object.keys(made).filter((k) => !empty(k, made[k]))
		: [...Object.keys(effect?.set ?? {}), ...(effect?.unset ?? [])].filter((k) => k.startsWith('data.')).map((k) => k.slice('data.'.length));
	return [...new Set(keys.map((k) => OLD[k] ?? k))];
}

/** The versions of a spec that are `page`'s: those that touched a key it shows, and the first, where every page began. */
export const versionsOf = (all: SpecVersion[], page: Page, verb: string): SpecVersion[] =>
	all.filter((v) => v.effect?.create || touched(v).some((k) => shows(page, k, verb)));

/** The other pages whose keys `v` touched that `page` does not show. */
export const alsoChanges = (v: SpecVersion, page: Page, verb: string): Page[] => [
	...new Set(touched(v).flatMap((k) => (shows(page, k, verb) ? [] : (SHOWN_ON[k] ?? []))))
];

/** A spec as an entry's version stores it, said as the CLI reads it: its old names the new, a key only a subfield declares in its list. */
export function stored(data: Record<string, unknown>): Spec {
	const spec: Record<string, unknown> = { ...data };
	const labels: Label[] = [['key_above', 'over'], ['key_below', 'under']].flatMap(([key, at]) => (data[key] ? [{ show: `${data[key]}`, at }] : []));
	if (labels.length) spec.labels ??= labels;
	for (const [old, now] of Object.entries(OLD)) {
		if (now !== 'labels' && old in data) spec[now] ??= data[old];
		delete spec[old];
	}
	const lists = { id_keys: [...((data.id_keys as string[]) ?? [])], data_keys: [...((data.data_keys as string[]) ?? [])] };
	const listed = [...lists.id_keys, ...lists.data_keys].map((k) => k.split('=')[0]);
	for (const [name, sub] of Object.entries((data.subfields as Record<string, Subfield>) ?? {})) {
		if (listed.includes(name)) continue;
		const value = sub.default == null ? '' : typeof sub.default === 'string' ? sub.default : JSON.stringify(sub.default);
		lists[sub.in_slug ? 'id_keys' : 'data_keys'].push(sub.required && !value ? name : `${name}=${value}`);
	}
	return { ...spec, ...lists } as unknown as Spec;
}

/** `page`'s keys that `spec` sets. */
export const pageKeys = (spec: Spec, page: Page): string[] =>
	Object.keys(SHOWN_ON).filter((k) => k !== 'field' && k !== 'declared' && shows(page, k, spec.verb) && !empty(k, spec[k]));

/** The ONE `setup F` that gives `now` back every key `page` shows as `then` had it, and no other; null where they are the same. */
export function putBackArgv(now: Spec, then: Spec, page: Page): string[] | null {
	const back: Spec = { ...now };
	// The name is a rename's to change, `declared` nothing's, and a spec from before kinds names no verb.
	for (const k of Object.keys(SHOWN_ON)) if (k !== 'field' && k !== 'declared' && shows(page, k, now.verb)) back[k] = then[k];
	return changeArgv(now, { ...back, verb: back.verb ?? now.verb });
}
