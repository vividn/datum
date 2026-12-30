// Every command the page sends on its own still parses, and its JSON still
// has the keys the page reads — in node, with no browser (da-1y9gi).
//
// vividn, 2026-10-08: «a (quick) extra test to make sure every wasm call that
// the frontend is valid … could prevent drift when for example the rust api
// changes». The calls are `#lib/calls.ts`'s exports; each runs, with the
// samples below, through the same wasm CLI the page runs, on a copy of one
// seeded database, as `runners/wasi.ts` runs it. A usage error — a flag,
// subcommand or argument the CLI no longer takes — fails it, and so does a
// key the page reads that no answer carries, naming the files that send it.
// The keys are every one `Reads` — the types the call sites parse each
// answer into — names, walked by the TypeScript checker (da-qy4w0).
// What a call does at RUN time is not this test's business: an expel of a
// member that is not there may fail, as long as it fails as an expel.
//
// The last test keeps the list whole: a command spelled out at a `run`-like
// call site, instead of built in calls.ts, fails it.

import test, { describe } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { File as MemFile, OpenFile, WASI } from '../src/lib/vendor/browser_wasi_shim/index.js';
import ts from 'typescript';
import { resolveLibAsSource } from './support/libhook.mjs';
import { exec } from './support/process.mjs';

resolveLibAsSource();
const calls = await import('../src/lib/calls.ts');
const { DB_FILES, MemoryHandle, opfsDirectory, Sink, staged } = await import('../src/lib/wasiFs.ts');
const { paneArgv } = await import('../src/lib/panes.ts');
const { DEFAULT_STATS, statsArgv } = await import('../src/lib/stats.ts');

const web = fileURLToPath(new URL('..', import.meta.url));
const module = await WebAssembly.compile(readFileSync(join(web, 'src/lib/wasm/datum-cli.wasm')));

/** `datum <argv>` on `handles`, as `runners/wasi.ts` runs it: one command on an instance of its own. */
function datum(handles, argv, { stdin = '', stage, client = 'calls' } = {}) {
	const stdout = new Sink();
	const stderr = new Sink();
	const dir = opfsDirectory('/data', handles, stage);
	const fds = [new OpenFile(new MemFile(new TextEncoder().encode(stdin))), stdout, stderr, dir];
	const vars = ['HOME=/data', 'DATUM_HOME=/data', 'DATUM_DB=/data/datum.db', 'TZ=UTC', `DATUM_CLIENT_ID=${client}`, 'FORCE_COLOR=1'];
	const wasi = new WASI(['datum', ...argv], vars, fds, { debug: false });
	const code = exec(module, wasi);
	return { code, stdout: stdout.text(), stderr: stderr.text(), stage: staged(dir) };
}

const bytes = (handle) => {
	const buffer = new Uint8Array(handle.getSize());
	handle.read(buffer, { at: 0 });
	return buffer;
};
/** A copy of every file, so one call cannot change what the next one sees. */
function copy(handles) {
	return new Map(
		[...handles].map(([file, handle]) => {
			const fresh = new MemoryHandle();
			fresh.write(bytes(handle), { at: 0 });
			return [file, fresh];
		})
	);
}

// ---- what the page reads -------------------------------------------------------

/**
 * `Reads`, as each call's paths: dotted, with `[]` after a segment for any
 * element of an array (a leading one: the answer itself is one) and `{}`
 * for any value of a map. Every key of every type, nested — each member
 * of a union's — but under a property tagged `@shallow`; an array or a map
 * of plain values is its key alone, and a type met again inside itself
 * stops there. A type the checker cannot see into (`any`: an import it
 * could not resolve) fails, rather than passing with nothing to check.
 */
function readsOf(file) {
	const program = ts.createProgram([file], {
		strict: true,
		noEmit: true,
		skipLibCheck: true,
		target: ts.ScriptTarget.ESNext,
		module: ts.ModuleKind.ESNext,
		moduleResolution: ts.ModuleResolutionKind.Bundler,
		allowImportingTsExtensions: true
	});
	const checker = program.getTypeChecker();
	const exported = checker.getExportsOfModule(checker.getSymbolAtLocation(program.getSourceFile(file)));
	const reads = checker.getDeclaredTypeOfSymbol(exported.find((s) => s.name === 'Reads'));
	let call;
	const walk = (type, key, seen) => {
		type = checker.getNonNullableType(type);
		assert.ok(!(type.flags & ts.TypeFlags.Any), `Reads.${call}: «${key}» is any`);
		if (type.isUnion()) return [...new Set(type.types.flatMap((t) => walk(t, key, seen)))];
		if (seen.includes(type)) return [key];
		const keyed = type.flags & ts.TypeFlags.Object || type.isIntersection();
		const props = keyed ? checker.getPropertiesOfType(type) : [];
		// An array's elements, or the values of a map with no key of its own: named only where they have keys.
		const each = checker.isArrayType(type)
			? [checker.getTypeArguments(type)[0], '[]']
			: keyed && !props.length && checker.getIndexInfosOfType(type)[0]
				? [checker.getIndexInfosOfType(type)[0].type, '{}']
				: null;
		if (each) {
			const paths = walk(each[0], key + each[1], [...seen, type]);
			return paths.length === 1 && paths[0] === key + each[1] ? [key] : paths;
		}
		if (!props.length) return [key];
		return props
			.flatMap((p) =>
				p.getJsDocTags().some((tag) => tag.name === 'shallow')
					? [p.name]
					: walk(checker.getTypeOfSymbol(p), p.name, [...seen, type])
			)
			.map((path) => (key ? `${key}.${path}` : path));
	};
	return Object.fromEntries(
		checker.getPropertiesOfType(reads).map((p) => [(call = p.name), walk(checker.getTypeOfSymbol(p), '', [])])
	);
}
const READS = readsOf(join(web, 'src/lib/calls.ts'));

// ---- the seeded database -----------------------------------------------------

const PLAN = { name: 'nightly', kind: 's3', config: {}, dbs: ['datum'], every: 86_400, slots: 7 };
const LAYOUT = { version: 1, name: 'desk', root: { kind: 'leaf' }, designedFor: 'desktop' };
const seeded = new Map(DB_FILES.map((file) => [file, new MemoryHandle()]));
const seed = (argv, opts) => {
	const r = datum(seeded, argv, opts);
	assert.equal(r.code, 0, `seed: datum ${argv.join(' ')}: ${r.stderr}`);
	return r;
};
seed(['start', 'work', '30m', '-t', '-240']);
seed(['occur', 'coffee', '-t', '-180']);
seed(['switch', 'mood', 'happy', '-t', '-120']);
seed(['switch', 'mood', 'calm', '-t', '-60']);
seed(['start', 'walk']);
seed(['track', 'coffee', '--verb', 'occur']);
seed(['timezone', 'UTC', '-t', '-30']);
// Every key a spec leaves out when empty, on a spec that has it.
const SPEC = { verb: 'occur', color: null, description: null, allowed_states: null, state_colors: {} };
const SIZE = { required: false, value_type: 'string', in_slug: false, default: 'big' };
seed(
	calls.specArgv({
		...SPEC,
		field: 'coffee',
		symbol: 'c',
		anchorable: true,
		render: true,
		symbol_by: { key: 'size', map: { big: 'C' } },
		icon: '<svg viewBox="0 0 1 1"/>',
		remainder: 'note',
		string_remainder: true,
		subfields: { size: SIZE }
	})
);
seed(calls.specArgv({ ...SPEC, field: 'mood', verb: 'switch', never_false: true, relative_to: 'coffee', anchor_pos_ratio: 0.5, anchor_size_ratio: 0.5, state_descriptions: { happy: 'up' }, state_symbols: { happy: 'h' }, state_lookup_field: 'feeling', comment_remainder: true }));
// An archived state, which the setup form lists under the states (da-sbgff).
seed(['setup', 'mood', '--add-state', 'happy', '--add-state', 'gone']);
seed(['setup', 'mood', '--archive-state', 'gone']);
// A field a template covers, whose spec names it.
seed(['setup', 'job__%hid:8%', '--verb', 'occur']);
seed(['occur', 'job__abcd1234']);
seed(['alias', 'set', 'cof', 'occur coffee']);
seed(calls.savePlanArgv(PLAN, false));
seed(calls.newLayoutArgv(LAYOUT, 'k'));
seed(calls.updateLayoutArgv({ ...LAYOUT, root: { kind: 'split' } }, 'k'));
// Started by another client: `sync status` lists it as a member besides this copy.
seed(calls.newInviteArgv(), { client: 'phone' });
// An admin it adds and removes, which leaves a notice of the unlock, and one
// it adds again, locking it: each from a key file made in the stage.
const KEYS = seed(calls.adminAddArgv('/data/stage/first.key'), { client: 'phone', stage: {} }).stage;
seed([...calls.adminRemoveArgv('first.key', true), '--admin-key', '/data/stage/first.key'], { client: 'phone', stage: KEYS });
seed(calls.adminAddArgv('/data/stage/admin.key'), { client: 'phone', stage: {} });
// The index the page stages names its database, keeping the rotation flat
// in the one folder a stage is (`backupOne`, da-o6fvk), with the plan's
// period and cap for the step to read (da-tsna7).
const FLAT = new TextEncoder().encode(
	JSON.stringify({ dbs: { '/data/datum.db': { every_secs: PLAN.every, slots: PLAN.slots || null } } })
);
const STAGE = seed(calls.backupToArgv(), { stage: { 'index.json': FLAT } }).stage;
const FILE = Object.keys(STAGE).find((file) => file !== 'index.json');
const BACKUP = seed(calls.backupArgv()).stdout;
const KIT = readFileSync(join(web, '../kits/sample.toml'), 'utf8');
// A kit with a widget, and two chores it lists: one done today so its row is
// painted, and one long overdue so its row has a background.
seed([...calls.kitInstallArgv(), '--yes'], { stdin: readFileSync(join(web, '../kits/chores.toml'), 'utf8') });
seed(['newchore', 'vacuum', '7']);
seed(['vacuum']);
seed(['newchore', 'dishes', '7']);
seed(['occur', 'dishes', '-T', 'next_date=2000-01-01']);
// A join it was handed and a member refused (da-4qpwf): `chain list` and `status` say it.
// With the chain's devices and vault, as a passkey's sign-in reads them from the account's pages (da_buol0ko5).
const LISTED = [{ id: 'ab'.repeat(32), label: 'laptop', kind: 'member' }];
seed(['sync', 'pending-join', '--hold', 'ticket', '--about', JSON.stringify({ from: 'laptop', chain: 'c0ffee', expires: 1, devices: LISTED, vault: 'dropbox' })]);
seed(['sync', 'pending-join', '--refused', 'invite already used']);
const MEMBER = JSON.parse(seed(calls.syncStatusArgv()).stdout).members[0].endpoint;
const HID = JSON.parse(seed(calls.layoutsArgv()).stdout).rows.find((r) => r.data?.name).hid;

// ---- what each call is asked with ------------------------------------------------

/** Arguments for every call that takes some: one list per run. A call with none is run once, bare. */
/** A spec with nothing set. */
const SPEC_ROWS = { field: 'coffee', verb: 'occur', color: null, description: null, allowed_states: null, state_colors: {} };

const SAMPLES = {
	helpArgv: [[], ['db backup']],
	dbIconArgv: [[], ['book']],
	dryRunArgv: [[['switch', 'mood', 'happy', '-qq', 'dur=10m']], [['moment', 'coffee', '-q']]],
	fieldArgv: [['coffee'], ['mood'], ['never-logged'], ['job__abcd1234'], ['timezone']],
	tailArgv: [[{}], [{ field: 'mood', count: 5, above: HID }]],
	showAllArgv: [[statsArgv(DEFAULT_STATS)], [statsArgv(DEFAULT_STATS, 'mood')], [statsArgv({ range: 'all' }, 'coffee')]],
	statsArgv: [[DEFAULT_STATS], [{ range: 'all' }, 'coffee']],
	specShowArgv: [['coffee'], ['mood']],
	specHistoryArgv: [['coffee'], ['mood']],
	entryArgv: [[HID]],
	completeArgv: [[['moment'], ''], [['change', 'mood'], 'ha'], [['db'], '']],
	entryDocsArgv: [[HID]],
	statesArgv: [['mood']],
	entrySpanArgv: [[HID]],
	entryTimesArgv: [[[HID, HID]]],
	timeReadArgv: [['9:15am'], ['yesterday 10am']],
	entriesHistoryArgv: [[[HID]], [[HID, HID]]],
	stepArgv: [[[HID]]],
	specDiffArgv: [['mood', 1, 1]],
	revertToVersionArgv: [[HID, 1]],
	renameStateArgv: [['mood', 'calm', 'serene', true], ['mood', 'calm', 'serene']],
	renameFieldArgv: [['coffee', 'drink', true], ['mood', 'feeling'], ['coffe', 'coffee', true, true], ['coffe', 'coffee', false, true]],
	bandArgv: [[400, 40], [400, 40, 3]],
	geometryArgv: [[400, 40]],
	layersArgv: [[['2026-10-25', '2026-10-28'], false], [['2026-10-27'], true, true]],
	nowviewSpec: [['30m'], ['0', new Date().toISOString(), true], ['30m', new Date().toISOString(), false, new Date(Date.now() - 600_000).toISOString()]],
	pressArgv: [
		[{ field: 'coffee', shape: { kind: 'moment' } }],
		[{ field: 'walk', shape: { kind: 'on/off' }, current: true }],
		[{ field: 'work', shape: { kind: 'on/off' }, current: false }],
		[{ field: 'mood', shape: { kind: 'change' } }, 'happy']
	],
	declareArgv: [
		['tea', { verb: 'occur', color: '', description: '', states: [] }],
		[
			'tea',
			{
				verb: 'switch',
				color: '#00ff00',
				description: '',
				states: [{ name: 'hot', color: '#ff0000', description: '' }],
				keys: [
					{ name: 'cups', kind: 'default', value: '1', value_type: 'number', in_slug: false },
					{ name: 'brand', kind: 'required', value: '', value_type: 'any', in_slug: true },
					{ name: 'note', kind: 'optional', value: '', value_type: 'any', in_slug: false },
					{ name: 'size', kind: 'assign', value: 'big', value_type: 'any', in_slug: false },
					{ name: 'words', kind: 'optional', value: '', value_type: 'any', in_slug: false, rest: 'SR' }
				]
			},
			true
		]
	],
	changeArgv: [
		[SPEC_ROWS, { ...SPEC_ROWS, color: '#123456', render: false }],
		[{ ...SPEC_ROWS, y: 0.2, height: 0.1 }, { ...SPEC_ROWS, relative_to: 'walk', anchor_pos_ratio: -0.5, anchor_size_ratio: 0.5, anchorable: true, no_autoalias: true }]
	],
	specArgv: [[{ field: 'coffee', verb: 'occur', color: '#123456', description: 'beans', allowed_states: null, state_colors: {} }]],
	// A label may begin with `-`, as `chain join --label=-desk` takes it (da_jgkauo9e).
	renameArgv: [['phone'], ['phone', MEMBER], ['-desk']],
	unsetRenameArgv: [[]],
	labelCheckArgv: [['kitchen'], ['-desk']],
	userArgv: [['bea'], ['']],
	expelArgv: [[MEMBER]],
	vaultForgetArgv: [[], [true]],
	newInviteArgv: [[], [true]],
	agentArgv: [
		[{ level: 'full' }],
		[{ level: 'light', write: true, window: '90d', expires: '7d', label: 'bot' }],
		[{ level: 'write' }],
		// Its fields, as typed in the form: spaces dropped (da-f7orx).
		[{ level: 'write', fields: 'coffee, mood' }],
		// A reading code narrowed to some fields (da-9ov2k).
		[{ level: 'full', write: true, fields: 'coffee, mood' }],
		// A writer granted any entry, the person's too (da-10145).
		[{ level: 'full', write: true, anyEntry: true }],
		[{ level: 'write', fields: 'coffee', anyEntry: true }],
		[{ level: 'light', window: '30d', fields: 'coffee' }],
		// «Add agent»'s expiry choices (da-4cw3v), each one `--expires` reads.
		...['30d', '60d', '90d', '6mo', '1y', 'never'].map((expires) => [{ level: 'full', expires }])
	],
	accountArgv: [[], ['c1']],
	accountRecordArgv: [[], ['http://127.0.0.1:1/', 'ab']],
	accountReadArgv: [['ab']],
	accountDevicesArgv: [[{ chain: 'c0ffee', vault: null, pages: [] }]],
	accountSealArgv: [['https://datum.day/sync/login#nothing']],
	accountApproveArgv: [['https://datum.day/sync/approve#e30']],
	grantArgv: [[MEMBER, 'member', 'ticket', 'invite'], [MEMBER, 'reader', 'ticket', 'invite', 'work']],
	roleArgv: [[MEMBER, 'reader']],
	wipeArgv: [[MEMBER]],
	unjoinArgv: [[MEMBER], [MEMBER, true]],
	ackArgv: [['unlock'], [MEMBER]],
	adminAddArgv: [['not-a-key']],
	adminRemoveArgv: [['not-a-key'], ['not-a-key', true]],
	approveArgv: [['https://datum.day/sync/approve#nothing']],
	qrArgv: [['hello']],
	pausedArgv: [[true], [false]],
	relayArgv: [['https://relay.example/'], [null]],
	dbPurgeArgv: [[]],
	dbPurgeProbeArgv: [[], [['--leave', '--force']], [['--rejoin']]],
	dbPurgeChainArgv: [[], [true]],
	restorePreviewArgv: [[calls.restoreArgv()], [[...calls.restoreArgv(), '--hard', '--leave']], [[...calls.restoreArgv(), '--hard', '--chain']], [calls.restoreStagedArgv(FILE)]],
	restoreStagedArgv: [[FILE]],
	savePlanArgv: [[PLAN, false], [PLAN, true]],
	deletePlanArgv: [[PLAN.name]],
	backupToArgv: [[]],
	planReachArgv: [[PLAN, 86_400]],
	newLayoutArgv: [[{ ...LAYOUT, name: 'phone' }], [{ ...LAYOUT, name: 'phone' }, 'k']],
	updateLayoutArgv: [[LAYOUT], [LAYOUT, 'k']],
	layoutHistoryArgv: [[LAYOUT.name]],
	layoutRevertArgv: [[LAYOUT.name], [LAYOUT.name, 1]],
	deleteLayoutArgv: [[HID]],
	keepAttachmentArgv: [[]],
	attachmentArgv: [['a'.repeat(64)]],
	deleteHidsArgv: [[[HID]]],
	endArgv: [['mood', 'calm'], ['mood', ['calm', 'happy']]],
	trackArgv: [[['coffee']], [['coffee', 'tea']]],
	ignoreArgv: [[['coffee']], [['coffee', 'tea']]],
	kitWidgetArgv: [['chorelist'], ['chorelist --all']],
	tutorialAliasArgv: [['setup-tutorial']]
};

/** What a call that reads its standard input is given. */
const GRANT = '{"store":"dropbox","client_id":"k","refresh_token":"r","account_id":"dbid:a","scope":"s"}';
const GIVEN = '{"listing": [], "deleted": [], "got": {}}';
const STDIN = { vaultKeepArgv: GRANT, vaultApplyArgv: GIVEN, vaultPushArgv: GIVEN, vaultFailedArgv: 'Dropbox refused the grant', keepAttachmentArgv: 'data:image/gif;base64,R0lGODlhAQABAAAAACw=', mergeArgv: BACKUP, restoreArgv: BACKUP, restorePreviewArgv: BACKUP, kitInstallArgv: KIT, tutorialKitArgv: KIT };

/**
 * Run on a database of its own: an invite takes a member, and the seeded
 * copy is none — a client of its own re-keys it — so it starts a chain, as
 * a first invite does.
 */
const FRESH = new Set(['newInviteArgv']);

/**
 * Run on a database of conflicts (da-6cutb): `debug conflicts`, which the
 * seeded copy — in a chain, holding real entries — refuses.
 */
const CONFLICTED = new Map(DB_FILES.map((file) => [file, new MemoryHandle()]));
assert.equal(datum(CONFLICTED, ['debug', 'conflicts', '1']).code, 0);
const CLASH = JSON.parse(datum(CONFLICTED, calls.conflictsArgv()).stdout).find((e) => e.conflicts.state).hid;
SAMPLES.resolveArgv = [[CLASH], [CLASH, 'merge'], [CLASH, '', { state: 'b' }], [CLASH, 'use-a', { state: '"typed"' }]];
const ON_CONFLICTED = new Set(['conflictsArgv', 'resolveArgv']);

/**
 * Run on a database of its own in an open chain (da-bdyor): an agent's code
 * takes a chain, and the seeded one is locked, its admin's key gone.
 */
const OPENED = new Map(DB_FILES.map((file) => [file, new MemoryHandle()]));
assert.equal(datum(OPENED, calls.newInviteArgv()).code, 0);
const ON_OPENED = new Set(['agentArgv']);

/** Run on a copy with a vault's grant kept (da-ogywr): the status the page reads names its account. In the
 * open chain's copy, a full member, whose keep sets the vault's pin, so its names key is the chain's (da-jwhg0). */
const VAULTED = copy(OPENED);
assert.equal(datum(VAULTED, calls.vaultKeepArgv(), { stdin: GRANT }).code, 0);
const ON_VAULTED = new Set(['vaultArgv', 'vaultForgetArgv', 'vaultGrantArgv', 'vaultApplyArgv']);
/** The same with an S3 grant, whose answer names its bucket (da_71y0a87k): `vaultArgv` and `vaultGrantArgv` are read on both. */
const S3_VAULTED = copy(OPENED);
const S3_GRANT = '{"store":"s3","endpoint":"https://s3.example.test","region":"r","bucket":"b","prefix":"p/","access_key_id":"k","secret_access_key":"s"}';
assert.equal(datum(S3_VAULTED, calls.vaultKeepArgv(), { stdin: S3_GRANT }).code, 0);

/** Run on the open chain's copy with a grant and an entry (da-zi3ix): a member there pushes, so its answer puts. */
const PUSHING = copy(OPENED);
assert.equal(datum(PUSHING, calls.vaultKeepArgv(), { stdin: GRANT }).code, 0);
assert.equal(datum(PUSHING, ['occur', 'coffee', '-y']).code, 0);
const ON_PUSHING = new Set(['vaultPushArgv']);
/** The same once the page's pull and push ran (da_oi2rlnh0): its status says when, and read by another
 * client, whose member list holds this one, its grant works. */
const EXCHANGED = copy(PUSHING);
for (const argv of [calls.vaultApplyArgv(), calls.vaultPushArgv()]) assert.equal(datum(EXCHANGED, argv, { stdin: GIVEN }).code, 0);

/** A pane's box, which a sized pane's argv is given as `CliPane.svelte` gives it. */
const BOX = { width: 600, height: 300 };

/** Every argv `name` is sent as. */
function argvsOf(name, value) {
	const runs = typeof value === 'function' ? (SAMPLES[name] ?? (value.length ? [] : [[]])) : [[]];
	assert.ok(runs.length, `${name} takes arguments: give it a sample in SAMPLES`);
	return runs.map((args) => {
		const built = typeof value === 'function' ? value(...args) : value;
		return Array.isArray(built) ? built : paneArgv(built.argv, BOX);
	});
}

const isJson = (argv) => argv.includes('--json') || argv.some((w, i) => w === '--show' && /^(json|all)$/.test(argv[i + 1]));

/** The JSON in `stdout`: all of it, or — after `--show all`'s table — its last line; null for none. */
function parse(stdout) {
	for (const text of [stdout, stdout.trimEnd().split('\n').at(-1)]) {
		try {
			return JSON.parse(text);
		} catch {
			// Not this one.
		}
	}
	return null;
}

/** The values `segment` names in `value`: a key's, every element's for `[]`, every value's for `{}`. */
function at(value, segment) {
	const [, inner, of] = segment.match(/^(.*?)(\[\]|\{\})?$/);
	const keyed = (v) => v !== null && typeof v === 'object';
	if (!of) return !inner ? [value] : keyed(value) && inner in value ? [value[inner]] : [];
	return at(value, inner).flatMap((v) => (of === '[]' ? (Array.isArray(v) ? v : []) : keyed(v) && !Array.isArray(v) ? Object.values(v) : []));
}

/** Whether `path` (`readsOf`'s spelling) is found in `value`: in some element or value, for `[]` and `{}`. */
const has = (value, [segment, ...rest]) => segment === undefined || at(value, segment).some((v) => has(v, rest));

// ---- where each call is sent from -------------------------------------------------

const src = join(web, 'src');
const sources = readdirSync(src, { recursive: true })
	.filter((file) => /\.(ts|svelte)$/.test(file) && !file.includes('wasm/'))
	.map((file) => ({ file: relative(web, join(src, file)), text: readFileSync(join(src, file), 'utf8') }));
const sitesOf = (name) =>
	sources.filter(({ file, text }) => !file.endsWith('lib/calls.ts') && new RegExp(`\\b${name}\\b`).test(text)).map(({ file }) => file);

const USAGE = /^Error: (Invalid argument|Missing required key|Extra data with no matching key)/m;
const named = Object.entries(calls);

describe('every call the page sends', () => {
	for (const [name, value] of named) {
		test(name, () => {
			const sites = sitesOf(name);
			assert.ok(sites.length, `${name} is exported by calls.ts and sent from nowhere`);
			const at = `${name} (sent from ${sites.join(', ')})`;
			const answers = [];
			for (const argv of argvsOf(name, value)) {
				const handles = FRESH.has(name)
					? new Map(DB_FILES.map((file) => [file, new MemoryHandle()]))
					: copy(ON_CONFLICTED.has(name) ? CONFLICTED : ON_OPENED.has(name) ? OPENED : ON_VAULTED.has(name) ? VAULTED : ON_PUSHING.has(name) ? PUSHING : seeded);
				const r = datum(handles, argv, { stdin: STDIN[name] ?? '', stage: { ...STAGE } });
				assert.doesNotMatch(r.stderr, USAGE, `${at}: datum ${argv.join(' ')}`);
				if (isJson(argv)) {
					assert.ok(READS[name], `${at} asks for JSON: name the type the page reads it as in Reads`);
					assert.equal(r.code, 0, `${at}: datum ${argv.join(' ')}: ${r.stderr}`);
				}
				// Some answer JSON unasked (`sync new-invite`), and some samples do not (a purge's `--yes`).
				if (READS[name] && r.code === 0) answers.push(parse(r.stdout));
			}
			if (name === 'vaultArgv' || name === 'vaultGrantArgv') answers.push(parse(datum(copy(S3_VAULTED), value()).stdout));
			// The account sheet reads whether a vault keeps a copy (da_2k5n0l1i), which only a copy with one says.
			if (name === 'syncStatusArgv') answers.push(parse(datum(copy(VAULTED), value()).stdout), parse(datum(copy(EXCHANGED), value(), { client: 'other' }).stdout));
			const missing = (READS[name] ?? []).filter((path) => !answers.some((answer) => has(answer, path.split('.'))));
			assert.deepEqual(missing, [], `${at}: no answer has these keys, which the page reads`);
		});
	}

	// The check above is only as good as USAGE: a CLI that said it otherwise would pass every call.
	test('a flag, subcommand or argument the CLI does not take is seen as a usage error', () => {
		for (const argv of [['head', '--metrik', 'occur'], ['sync', 'chainz', 'list'], ['sync', 'chain', 'rename', 'a', 'b', 'c'], ['setup', 'show', 'mood']])
			assert.match(datum(copy(seeded), argv).stderr, USAGE, `datum ${argv.join(' ')}`);
	});

	test('Reads names only calls', () => {
		for (const name of Object.keys(READS)) assert.ok(name in calls, `Reads.${name} is no call`);
	});
});

// The seeded copy holds a chain `phone` started, under a key of its own (another client), and a
// refused join to another chain: it reads no chain through the account door, so it logs (da_rkohls0r).
test('a copy holding its chain otherwise than by the account door logs', () => {
	const r = datum(copy(seeded), ['occur', 'coffee', '-t', '-5']);
	assert.equal(r.code, 0, r.stderr);
});

test('no call site spells a command out instead of building it in calls.ts', () => {
	const grammar = JSON.parse(datum(copy(seeded), calls.grammarArgv()).stdout);
	const words = new Set(['help', ...grammar.flatMap((c) => [c.name, ...c.aliases])]);
	// The page's ways of running argv: `run` itself, and the wrappers over it.
	const site =
		/\b(?:(?:run|cli|must|step|feed|stdoutOf|internal|datum|data|restoreFile|json(?:<[^>]*>)?)\(|syncAct\([^,()]+,|exec\([^[()]*)\s*\[?\s*(?:'--db',\s*[^,]+,\s*)?'([a-z][a-z-]*)'/g;
	const spelled = sources.flatMap(({ file, text }) =>
		file.endsWith('lib/calls.ts')
			? []
			: [...text.matchAll(site)].filter((m) => words.has(m[1])).map((m) => `${file}:${text.slice(0, m.index).split('\n').length}: ${m[0]}`)
	);
	assert.deepEqual(spelled, []);
});

// Each edit a field's page makes, as the flags that write it (`changeArgv`, da_xf1obsvv): what they leave in the
// database is the spec the page drew, and taking the edit back leaves the spec there was.
test('the flags an edit writes leave the spec the page drew, and never its JSON', async () => {
	const { changeArgv, editedSpec, formOf } = await import('../src/lib/track.ts');
	const db = copy(seeded);
	const ok = (argv) => {
		const r = datum(db, argv);
		assert.equal(r.code, 0, `datum ${argv.join(' ')}: ${r.stderr}`);
		return r;
	};
	ok(['setup', 'tea', '--kind', 'change', '--states', 'hot,iced,cold', '--state-color', 'hot=#ff0000', '-k', 'cups', '-k', 'milk=', '-K', 'pot=', '--assign', 'brand=acme', '--y', '0.3', '--height', '0.1']);
	const laid = (spec, edit = (e) => e) => editedSpec(spec, edit(formOf(spec)));
	const read = () => JSON.parse(ok(['setup', 'tea', '--json']).stdout);
	const spec = read();
	const was = laid(spec);
	const row = (name, more = {}) => ({ name, color: '', description: '', glyph: '', ...more });
	const key = (name, more = {}) => ({ name, kind: 'required', value: '', value_type: 'any', in_slug: false, ...more });
	const place = (p) => (e) => ({ ...e, place: p });
	const states = (f) => (e) => ({ ...e, states: f(e.states) });
	const keys = (f) => (e) => ({ ...e, keys: f(e.keys) });
	const keyed = (name, more) => keys((ks) => ks.map((k) => (k.name === name ? { ...k, ...more } : k)));
	const edits = {
		'--kind': (e) => ({ ...e, verb: 'allday' }),
		'--color --description': (e) => ({ ...e, color: '#00aa00', description: '-5 and up' }),
		'--symbol --icon': (e) => ({ ...e, symbol: '▲', icon: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"/>' }),
		'--add-state': states((s) => [...s, row('a, b', { color: '#0000ff', description: 'both', glyph: '▼' })]),
		'--remove-state': states((s) => s.slice(1)),
		'--states': states((s) => [...s].reverse()),
		'--states --state-color (one removed and added again)': states((s) => [...s.slice(1), row('hot', { color: '#00ffff', description: 'again' })]),
		'--remove-state (every one)': states(() => []),
		'--never-false --no-autoalias --state-lookup-field': (e) => ({ ...e, neverFalse: true, autoalias: false, lookup: 'cup' }),
		'--data-key': keys((ks) => [...ks, key('size', { kind: 'default', value: '2', value_type: 'number' })]),
		'--data-key (respelled, typed)': keyed('cups', { kind: 'default', value: '3', value_type: 'number' }),
		'--id-key': keyed('cups', { in_slug: true }),
		'--remove-key': keys((ks) => ks.filter((k) => k.name !== 'cups')),
		'--key-order': keys((ks) => [...ks].reverse()),
		'--assign': keyed('milk', { kind: 'assign', value: 'oat' }),
		'--data-key (from an assign)': keyed('brand', { kind: 'required', value: '' }),
		'--id-assign': keyed('brand', { in_slug: true }),
		'--remainder --string-remainder': keys((ks) => [...ks, key('words', { kind: 'optional', rest: 'SR' })]),
		'--comment-remainder': keys((ks) => [...ks, key('comment', { kind: 'optional', rest: 'C' })]),
		'--y --height (cleared)': place({}),
		'--relative-to': place({ relative_to: 'coffee', anchor_pos_ratio: -0.25, anchor_size_ratio: 0.5 }),
		'--symbol-scale --anchorable --labels --hide': place({ y: 0.3, height: 0.1, symbol_scale: 2, symbol_aspect: 0.5, anchorable: true, render: false, labels: [{ show: 'cups', at: 'over' }, { show: 'at', at: 'under' }] })
	};
	for (const [what, edit] of Object.entries(edits)) {
		const now = laid(spec, edit);
		const forth = changeArgv(was, now);
		assert.ok(forth && !forth.includes('--from-json'), what);
		for (const flag of what.match(/--[a-z-]+/g)) assert.ok(forth.some((w) => w.split('=')[0] === flag), `${what}: ${forth.join(' ')}`);
		ok(forth);
		// A list emptied is stored as none.
		assert.deepEqual(laid(read()), { ...now, allowed_states: now.allowed_states?.length ? now.allowed_states : null }, `${what}: ${forth.join(' ')}`);
		// Nothing to say twice.
		assert.equal(changeArgv(laid(read()), now), null, what);
		const back = changeArgv(now, was);
		ok(back);
		assert.deepEqual(laid(read()), was, `${what}, taken back: ${back.join(' ')}`);
	}
	assert.equal(changeArgv(was, was), null);
});

// A field's pages (da_4v2q53wd): each key a spec stores is on one at least, or its changes would be in no page's versions.
test('every key a spec stores is shown by a page, and none that it does not', async () => {
	const { SHOWN_ON } = await import('../src/lib/fieldPages.ts');
	const keysOf = (file, struct) => {
		const body = readFileSync(join(web, '../crates/datum-core/src/field_spec', file), 'utf8').split(`pub struct ${struct} {`)[1].split('\n}')[0];
		return [...body.matchAll(/((?:^    #\[.*\n)*)^    pub (\w+):/gm)].filter(([, attrs]) => !/flatten|serde\(skip\)/.test(attrs)).map(([, , key]) => key);
	};
	const stored = [...keysOf('spec.rs', 'FieldSpec'), ...keysOf('presentation.rs', 'PresentationSpec')];
	assert.ok(stored.length > 30, stored.join());
	assert.deepEqual(Object.keys(SHOWN_ON).sort(), stored.sort());
	for (const [key, pages] of Object.entries(SHOWN_ON)) assert.ok(pages.length, key);
});

test("a page's revert gives back every key it shows and no other page's, and its redo the rest", async () => {
	const { putBackArgv, SHOWN_ON, stored, touched, versionsOf, alsoChanges } = await import('../src/lib/fieldPages.ts');
	const db = copy(seeded);
	const ok = (argv) => {
		const r = datum(db, argv);
		assert.equal(r.code, 0, `datum ${argv.join(' ')}: ${r.stderr}`);
		return r.stdout;
	};
	const history = () => JSON.parse(ok(calls.specHistoryArgv('tea')));
	const asOf = (version) => {
		const { a, b } = JSON.parse(ok(calls.specDiffArgv('tea', history()[0].version, version)));
		return [stored(a.snapshot.data), stored(b.snapshot.data)];
	};
	ok(['setup', 'tea', '--kind', 'change', '--states', 'hot,iced,cold', '-k', 'cups']);
	ok(['setup', 'tea', '--archive-state', 'cold']);
	ok(['setup', 'tea', '--color', '#ff0000', '--description', 'x', '--tags', 'a,b', '--symbol', '▲', '--state-color', 'hot=#00ff00', '--symbol-by', 'cups', '--symbol-map', '2=▼', '--never-false', '--y', '0.2', '--z-index', '0.5', '--labels', 'cups=over', '--hide',
		'--id-template', '%cups%', '-k', 'milk=', '--key-type', 'cups=number', '--assign', 'brand=acme', '--state-key', 'hot=sugar', '--state-assign', 'iced=ice=yes', '-C', '--conflict', 'merge', '--key-conflict', 'cups=replace', '--only-listed-keys', '--only-listed-states', '--no-autoalias', '--take-word', 'hot']);
	const top = history().length;
	const same = (a, b, keys, said) => {
		const of = (s) => Object.fromEntries(keys.map((k) => [k, s[k] == null || s[k] === false || (typeof s[k] === 'object' && !Object.keys(s[k]).length) ? null : s[k]]));
		assert.deepEqual(of(a), of(b), said);
	};
	for (const page of ['basics', 'appearance', 'data', 'aliases'])
		for (const version of [2, top]) {
			const [before, then] = asOf(version);
			const argv = putBackArgv(before, then, page);
			assert.ok(argv, `${page} to ${version}`);
			ok(argv);
			const [now] = asOf(version);
			const mine = Object.keys(SHOWN_ON).filter((k) => k !== 'declared' && SHOWN_ON[k].includes(page));
			same(now, then, mine, `${page} to ${version}: ${argv.join(' ')}`);
			same(now, before, Object.keys(SHOWN_ON).filter((k) => !mine.includes(k)), `${page} to ${version} changed another page: ${argv.join(' ')}`);
			assert.equal(putBackArgv(now, then, page), null);
		}

	ok(['setup', 'tea', '--description', 'y', '--draw']);
	const [v] = history();
	assert.deepEqual(touched(v).sort(), ['description', 'render']);
	assert.deepEqual(['basics', 'appearance', 'data'].map((p) => versionsOf([v], p, 'switch').length && alsoChanges(v, p, 'switch')), [['appearance'], ['basics'], 0]);
	ok(['setup', 'tea', '--color', '#0000ff']);
	const [c] = history();
	assert.deepEqual(['basics', 'appearance', 'data'].map((p) => versionsOf([c], p, 'switch').length && alsoChanges(c, p, 'switch')), [[], [], 0]);
	// A record's Appearance and Data are one page.
	assert.equal(versionsOf([c], 'data', 'add').length, 1);
});

test('a version from before keys were renamed is read by the names they have', async () => {
	const { putBackArgv, stored, touched } = await import('../src/lib/fieldPages.ts');
	const old = { field: 'tea', default_verb: 'occur', glyph: '▲', key_above: 'cups', strict: true, subfields: { cups: { required: true, value_type: 'number', in_slug: false, default: null } } };
	const { subfields, ...rest } = stored(old);
	assert.deepEqual(rest, { field: 'tea', verb: 'occur', symbol: '▲', labels: [{ show: 'cups', at: 'over' }], only_listed_keys: true, id_keys: [], data_keys: ['cups'] });
	assert.deepEqual(touched({ effect: { set: { 'data.glyph': '▲', modify_time: 'x' }, unset: ['data.key_above'] } }), ['symbol', 'labels']);
	assert.deepEqual(putBackArgv({ field: 'tea', verb: 'occur' }, stored(old), 'appearance'), ['setup', 'tea', '--symbol', '▲', '--labels', 'cups=over']);
});
