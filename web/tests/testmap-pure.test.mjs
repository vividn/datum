// The web test map's selection (da-e0gtq), with no browser: which test
// files a PR's changed files run, by file and by changed line (the skip rule,
// da-9msgc), the source-map reading the map is built with, and the preload
// that records a process at its exit.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
	DOC_READERS,
	MAP_READERS,
	MAX_BEHIND,
	READS_SRC,
	READS_TESTS,
	READS_TREE,
	SYNC_TESTS,
	CHAIN_TESTS,
	CHAINS,
	UPGRADE_TESTS,
	READS_BUILD,
	READS_PAGE,
	WHOLE_PAGE,
	actLines,
	choose,
	decodeMappings,
	definitionsOnly,
	functionsOf,
	hunksOf,
	linesOf,
	linesThatCount,
	mapReaders,
	importersOf,
	importsOf,
	namedBy,
	narrowing,
	ours,
	readersOf,
	rulesOver,
	sourceAt,
	toMapLines,
	UNKNOWN_TEST
} from '../scripts/testmap.mjs';

const MAP = {
	commit: 'abc123',
	files: {
		'tests/strip.test.mjs': ['src/lib/DayStrip.svelte', 'src/lib/fields.ts'],
		'tests/bar.test.mjs': ['src/lib/Prompt.svelte', 'src/lib/fields.ts'],
		'tests/tree.test.mjs': ['src/lib/layout/tree.ts']
	},
	always: []
};
const TESTS = Object.keys(MAP.files).sort();
const run = (changed, { map = MAP, behind = 0, tests = TESTS, acts } = {}) => choose({ map, behind, changed, tests, acts });
const picked = (r) => (assert.equal(r.full, undefined, `ran everything: ${r.full}`), [...r.picked.keys()].sort());

test('a changed component runs exactly the test files that executed it', () => {
	assert.deepEqual(picked(run(['web/src/lib/DayStrip.svelte'])), ['tests/strip.test.mjs']);
	assert.deepEqual(picked(run(['web/src/lib/fields.ts'])), ['tests/bar.test.mjs', 'tests/strip.test.mjs']);
	assert.equal(run(['web/src/lib/DayStrip.svelte']).picked.get('tests/strip.test.mjs'), 'web/src/lib/DayStrip.svelte');
});

test('a test file added or edited runs itself, and one the map does not know runs', () => {
	const tests = [...TESTS, 'tests/new.test.mjs'];
	assert.deepEqual(picked(run(['web/tests/tree.test.mjs'], { tests: TESTS })), ['tests/tree.test.mjs']);
	assert.deepEqual(picked(run(['web/src/lib/layout/tree.ts'], { tests })), ['tests/new.test.mjs', 'tests/tree.test.mjs']);
	assert.deepEqual(picked(run(['web/tests/gone.test.mjs'])), []);
	// One in a directory of its own runs itself too, not the whole suite.
	assert.deepEqual(picked(run(['web/tests/sub/x.test.mjs'], { tests: [...TESTS, 'tests/sub/x.test.mjs'] })), ['tests/sub/x.test.mjs']);
});

test('a test that reads src/ or the build as data runs on every selection', () => {
	const map = { ...MAP, always: ['tests/bar.test.mjs'] };
	assert.deepEqual(picked(run(['web/src/lib/layout/tree.ts'], { map })), ['tests/bar.test.mjs', 'tests/tree.test.mjs']);
});

test('a change to the suite itself, its fixtures or config runs everything', () => {
	for (const path of ['web/README.md', 'web/tests/fixtures/cli-parity.json', 'web/package.json', 'web/pnpm-lock.yaml', 'web/vite.config.ts', 'web/static/manifest.json', 'web/scripts/test.mjs']) {
		assert.match(run([path]).full?.join() ?? '', /the web suite reads it/, path);
	}
});

test("the web's build, a fixture it reads, a kit or CI runs everything", () => {
	for (const path of ['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'crates/datum-cli/tests/fixtures/x.json', 'kits/sample.toml', '.forgejo/workflows/ci.yml']) {
		assert.match(run(['web/src/lib/fields.ts', path]).full?.join() ?? '', /can reach the web/, path);
	}
	// What cannot reach it is passed over.
	const r = run(['web/src/lib/fields.ts', 'crates/datum-core/tests/x.rs', 'crates/datum-cli/tests/sync/a.rs', 'docs/a.md', 'README.md', 'xtask/src/testmap.rs']);
	assert.deepEqual(picked(r), ['tests/bar.test.mjs', 'tests/strip.test.mjs']);
	assert.equal(r.notes.length, 5);
});

test("a crate's source beside a web/src change is a note, and the web change keeps its selection (da-q587o)", () => {
	const crates = ['crates/datum-core/src/db.rs', 'crates/datum-cli/src/help.md', 'crates/datum-cli/Cargo.toml', 'crates/datum-cli/tests/fixtures.rs'];
	const r = run(['web/src/lib/DayStrip.svelte', ...crates]);
	assert.deepEqual(picked(r), ['tests/strip.test.mjs']);
	assert.deepEqual(
		r.notes,
		crates.map((p) => `${p}: a crate; staging's full web run tests it`)
	);
});

test('a migration runs the upgrade tests: alone with no map, stale or not, and beside a web change on top of its selection (da-ako1r)', () => {
	const migration = 'crates/datum-core/src/migrations/mod.rs';
	const tests = [...TESTS, ...UPGRADE_TESTS];
	const known = { ...MAP, files: { ...MAP.files, [UPGRADE_TESTS[0]]: [] } };
	const alone = [migration, 'crates/datum-core/src/schema.sql', 'docs/a.md'];
	for (const opts of [{}, { map: null }, { behind: MAX_BEHIND + 1 }, { behind: null }, { map: { ...MAP, always: ['tests/bar.test.mjs'] } }]) {
		assert.deepEqual(picked(run(alone, { tests, ...opts })), UPGRADE_TESTS);
	}
	assert.equal(run(alone, { tests }).picked.get(UPGRADE_TESTS[0]), `${migration}: a migration`);
	assert.deepEqual(picked(run([migration, 'web/src/lib/DayStrip.svelte'], { tests, map: known })), ['tests/strip.test.mjs', ...UPGRADE_TESTS].sort());
	// Beside what can reach the web, that decides, and any other crate file selects nothing.
	assert.match(run([migration, 'kits/sample.toml'], { tests }).full?.join() ?? '', /can reach the web/);
	assert.match(run([migration, 'web/src/lib/fields.ts'], { tests, map: null }).full?.join() ?? '', /no web test map/);
	assert.deepEqual(picked(run(['web/src/lib/DayStrip.svelte', 'crates/datum-core/src/db.rs'], { tests, map: known })), ['tests/strip.test.mjs']);
});

test('a doc runs the web tests that read the docs as they run: #2442 changed docs/sync.md and ran no guides-pure (da-ptjm7)', () => {
	const tests = [...TESTS, ...DOC_READERS];
	const known = { ...MAP, files: { ...MAP.files, ...Object.fromEntries(DOC_READERS.map((t) => [t, []])) } };
	for (const opts of [{ map: known }, { map: null }, { behind: null }]) {
		assert.deepEqual(picked(run(['docs/sync.md'], { tests, ...opts })), [...DOC_READERS].sort());
		assert.deepEqual(picked(run(['AGENTS.md'], { tests, ...opts })), [...DOC_READERS].sort());
	}
	assert.equal(run(['docs/sync.md'], { tests }).picked.get('tests/guides-pure.test.mjs'), 'docs/sync.md: a doc a web test reads');
	assert.deepEqual(picked(run(['docs/sync.md', 'web/src/lib/DayStrip.svelte'], { tests, map: known })), ['tests/strip.test.mjs', ...DOC_READERS].sort());
	// A picture the docs widget bundles is a doc too.
	assert.deepEqual(picked(run(['docs/basics/moment.svg'], { tests, map: known })), [...DOC_READERS].sort());
	// The control: no doc, none of them.
	assert.deepEqual(picked(run(['web/src/lib/DayStrip.svelte', 'README.md', 'docs/notes.txt'], { tests, map: known })), ['tests/strip.test.mjs']);
});

test('every test that reads docs/ or AGENTS.md, or opens a doc in the docs widget, is a doc reader, so a doc changed runs it', () => {
	const dir = new URL('.', import.meta.url);
	const reading = readdirSync(dir, { recursive: true, encoding: 'utf8' })
		.filter((f) => f.endsWith('.test.mjs') && f !== 'testmap-pure.test.mjs' && /['`](\.\.\/\.\.\/)?(docs\/|AGENTS\.md)|data-doc=/.test(readFileSync(new URL(f, dir), 'utf8')))
		.map((f) => `tests/${f}`);
	assert.deepEqual(reading.sort(), [...DOC_READERS].sort());
});

test('a web/src change runs the whole-page tests, by the map and by the narrow rule: #2519 changed a label and ran no vocabulary (da_0m700k3c)', () => {
	const tests = [...TESTS, ...WHOLE_PAGE];
	const label = ['web/src/lib/DayStrip.svelte'];
	const known = { ...MAP, files: { ...MAP.files, ...Object.fromEntries(WHOLE_PAGE.map((t) => [t, []])) } };
	assert.deepEqual(picked(run(label, { tests, map: known })), ['tests/strip.test.mjs', ...WHOLE_PAGE].sort());
	const narrow = choose({ changed: label, tests, readers: new Map() });
	assert.deepEqual(picked(narrow), [...WHOLE_PAGE].sort());
	assert.equal(narrow.picked.get(READS_PAGE[0]), 'web/src/lib/DayStrip.svelte: a whole-page test reads every word it draws');
	// The control: nothing under web/src or docs/, none of them.
	for (const changed of [['web/tests/support/app.mjs'], ['crates/datum-cli/src/lib.rs'], ['README.md']])
		for (const t of WHOLE_PAGE) assert.ok(!choose({ changed, tests, readers: new Map() }).picked?.has(t), `${changed}: ${t}`);
});

test('a docs/ change runs the tests reading the whole build, which bundles docs: #2523, docs alone, turned prodlevers red (da_0m700k3c)', () => {
	const tests = [...TESTS, ...WHOLE_PAGE, ...DOC_READERS];
	for (const opts of [{ readers: new Map() }, { map: MAP }, { map: null }]) {
		const r = choose({ behind: 0, changed: ['docs/sync-architecture.md'], tests, ...opts });
		for (const t of READS_BUILD) assert.equal(r.picked.get(t), 'docs/sync-architecture.md: a whole-page test reads the whole production build');
		for (const t of READS_PAGE) assert.ok(!r.picked.has(t), t);
	}
});

test("every test that reads the page's text and its titles, or all a production build emits, is a whole-page test", () => {
	const dir = new URL('.', import.meta.url);
	const sources = readdirSync(dir, { recursive: true, encoding: 'utf8' })
		.filter((f) => f.endsWith('.test.mjs') && f !== 'testmap-pure.test.mjs')
		.map((f) => [`tests/${f}`, readFileSync(new URL(f, dir), 'utf8')]);
	const page = sources.filter(([, s]) => /body\.innerText/.test(s) && /\[title\]/.test(s)).map(([t]) => t);
	const build = sources.filter(([, s]) => /\['build'/.test(s) && /readdirSync\([^)]*recursive: true/.test(s)).map(([t]) => t);
	assert.deepEqual(page.sort(), [...READS_PAGE].sort());
	assert.deepEqual(build.sort(), [...READS_BUILD].sort());
});

test('every test moving a file back a schema is an upgrade test, so a migration runs it', () => {
	const dir = new URL('.', import.meta.url);
	const moving = readdirSync(dir, { recursive: true, encoding: 'utf8' })
		.filter((f) => f.endsWith('.test.mjs') && /SET value = '\d+' WHERE key = 'schema_version'/.test(readFileSync(new URL(f, dir), 'utf8')))
		.map((f) => `tests/${f}`);
	assert.deepEqual(moving.sort(), [...UPGRADE_TESTS].sort());
});

test("a change to datum.day's sync store runs the web sync tests: #1601's diff and #1600's, alone and beside a web change (da-33tn8)", () => {
	const syncing = [...SYNC_TESTS, ...CHAIN_TESTS];
	const tests = [...TESTS, ...syncing];
	const known = { ...MAP, files: { ...MAP.files, ...Object.fromEntries(syncing.map((t) => [t, []])) } };
	// #1601 (8ba40167) and #1600 (fcabd5ce), neither of which ran syncgate.
	const pr1601 = ['crates/datum-cli/tests/sync_chain/handshake.rs', 'crates/datum-commands/src/commands/sync.rs', 'crates/datum-core/src/db/sync/peers.rs', 'crates/datum-parse/src/cli.rs', 'crates/datum-parse/src/parse/sync.rs', 'crates/datum-sync-wire/src/web.rs', 'crates/datum-sync/src/lib.rs'];
	const pr1600 = ['AGENTS.md', 'crates/datum-commands/tests/sync_uncovered_reads.rs', 'crates/datum-core/src/db/mod.rs', 'crates/datum-core/src/db/sync.rs', 'crates/datum-core/src/db/sync_uncovered.sql', 'crates/datum-core/src/db/sync/status.rs'];
	for (const diff of [pr1601, pr1600]) for (const opts of [{ map: known }, { map: null }, { behind: null }]) {
		const p = picked(run(diff, { tests, ...opts }));
		assert.ok(p.includes('tests/syncgate.test.mjs'), `syncgate not run: ${p}`);
		assert.deepEqual(p, [...new Set(syncing)].sort());
	}
	assert.equal(run(['crates/datum-sync-wire/src/web.rs'], { tests }).picked.get('tests/syncgate.test.mjs'), "crates/datum-sync-wire/src/web.rs: datum.day's sync store");
	assert.deepEqual(picked(run(['crates/datum-sync-wire/src/web.rs', 'web/src/lib/DayStrip.svelte'], { tests, map: known })), ['tests/strip.test.mjs', ...new Set(syncing)].sort());
	// #2645 changed `standing()` and ran none of these; staging went red on all three (da_mctc0zn5).
	const pr2645 = picked(run(['crates/datum-core/src/db/sync.rs'], { tests, map: known }));
	for (const t of ['tests/calls-pure.test.mjs', 'tests/first-paint.test.mjs', 'tests/sync-fit.test.mjs']) assert.ok(pr2645.includes(t), `${t} not run: ${pr2645}`);
	// The native transport and a crate's own tests reach no browser.
	assert.deepEqual(picked(run(['crates/datum-sync/src/lib.rs', 'crates/datum-sync-wire/tests/a.rs'], { tests, map: known })), []);
});

test('every test that starts a relay is a sync test, so a change to the sync store runs it', () => {
	const dir = new URL('.', import.meta.url);
	const relaying = readdirSync(dir, { recursive: true, encoding: 'utf8' })
		.filter((f) => f.endsWith('.test.mjs') && /\bstartRelay\(/.test(readFileSync(new URL(f, dir), 'utf8')))
		.map((f) => `tests/${f}`);
	assert.deepEqual(relaying.sort(), [...SYNC_TESTS].sort());
});

test('every test running a chain command with no relay is a chain test, so a change to the sync store runs it (da_mctc0zn5)', () => {
	const dir = new URL('.', import.meta.url);
	const chained = readdirSync(dir, { recursive: true, encoding: 'utf8' })
		.filter((f) => f.endsWith('.test.mjs') && CHAINS.test(readFileSync(new URL(f, dir), 'utf8')))
		.map((f) => `tests/${f}`)
		.filter((t) => !SYNC_TESTS.includes(t) && t !== 'tests/testmap-pure.test.mjs');
	assert.deepEqual(chained.sort(), [...CHAIN_TESTS].sort());
	assert.ok(CHAINS.test("app.run(['sync', 'chain', 'list'])") && CHAINS.test("readFile('v75_chain.sql')"));
});

// ci.yml installs WebKit where a selected test file says `webkit` or
// `iphone.mjs` (da-ssci6). A support module reaching WebKit under another name
// would leave the tests using it run with none, their iPhone legs skipped.
// fail-before.yml looks for the same on the parent (da_md68211h).
test("iphone.mjs is the one support module that reaches WebKit, and ci.yml's and fail-before.yml's WebKit installs look for it", () => {
	const dir = new URL('support/', import.meta.url);
	const reaching = readdirSync(dir).filter(
		(f) => f.endsWith('.mjs') && /\bwebkit\b[^;]*from 'playwright'|iphone\.mjs'/.test(readFileSync(new URL(f, dir), 'utf8'))
	);
	assert.deepEqual(reaching, ['iphone.mjs']);
	for (const yml of ['ci', 'fail-before'])
		assert.match(readFileSync(new URL(`../../.forgejo/workflows/${yml}.yml`, import.meta.url), 'utf8'), /grep -qsE 'webkit\|iphone\\\.mjs'/);
});

test('a use:act line added or taken out runs the double-outline sweep, live; any other change leaves it to staging (da-isvl4)', () => {
	const diff = [
		'diff --git a/web/src/lib/A.svelte b/web/src/lib/A.svelte',
		'--- a/web/src/lib/A.svelte',
		'+++ b/web/src/lib/A.svelte',
		'@@ -3 +3 @@',
		"-\t<button use:act={'run'} onclick={go}>Turn on sync</button>",
		"+\t<button use:act={'open'} onclick={go}>Turn on sync</button>",
		' \tunchanged use:act context'
	].join('\n');
	assert.equal(actLines(diff).length, 2);
	assert.deepEqual(actLines(diff.replaceAll('use:act', 'onclick')), []);
	const tests = [...TESTS, 'tests/act-taps-desktop.test.mjs', 'tests/act-taps-dialogs-menu.test.mjs', 'tests/act-guard.test.mjs'];
	const map = { ...MAP, files: { ...MAP.files, 'tests/act-taps-desktop.test.mjs': [], 'tests/act-taps-dialogs-menu.test.mjs': [], 'tests/act-guard.test.mjs': [] } };
	const sweep = ['tests/act-taps-desktop.test.mjs', 'tests/act-taps-dialogs-menu.test.mjs'];
	const r = run(['web/src/lib/DayStrip.svelte'], { map, tests, acts: actLines(diff) });
	assert.deepEqual(r.sweep, sweep);
	assert.deepEqual(picked(r), ['tests/act-guard.test.mjs', ...sweep, 'tests/strip.test.mjs'].sort());
	assert.match(r.picked.get(sweep[0]), /use:act/);
	// Beside the whole suite it is still named, so the run sets the sweep live.
	assert.deepEqual(run(['web/src/lib/DayStrip.svelte'], { map, tests, behind: MAX_BEHIND + 1, acts: actLines(diff) }).sweep, sweep);
	assert.deepEqual(run(['web/src/lib/DayStrip.svelte'], { map: null, tests, acts: actLines(diff) }).sweep, sweep);
	// No use:act line changed: the sweep's files are not picked, and it stays skipped.
	const none = run(['web/src/lib/DayStrip.svelte'], { map, tests });
	assert.deepEqual(none.sweep, []);
	assert.deepEqual(picked(none), ['tests/act-guard.test.mjs', 'tests/strip.test.mjs']);
});

test('the default layout or a sweep test changed runs the double-outline sweep too: #2707 and #2718 skipped it (da_enr04zvr)', () => {
	const tests = [...TESTS, 'tests/act-taps-desktop.test.mjs', 'tests/act-taps-dialogs-menu.test.mjs'];
	const map = { ...MAP, files: { ...MAP.files, 'tests/act-taps-desktop.test.mjs': [], 'tests/act-taps-dialogs-menu.test.mjs': [] } };
	const sweep = ['tests/act-taps-desktop.test.mjs', 'tests/act-taps-dialogs-menu.test.mjs'];
	const layout = run(['web/src/lib/layout/defaults.ts'], { map, tests });
	assert.deepEqual(layout.sweep, sweep);
	assert.match(layout.sweepWhy.join(), /defaults\.ts: the default layout/);
	const own = run(['web/tests/act-taps-dialogs-menu.test.mjs'], { map, tests });
	assert.deepEqual(own.sweep, sweep);
	assert.match(own.sweepWhy.join(), /act-taps-dialogs-menu\.test\.mjs: a double-outline sweep test/);
	assert.match(run(['web/src/lib/DayStrip.svelte'], { map, tests, acts: ['+use:act'] }).sweepWhy.join(), /use:act/);
	assert.deepEqual(run(['web/src/lib/layout/tree.ts', 'web/tests/strip.test.mjs'], { map, tests }).sweep, []);
});

test('a test or support file changed runs the rules over every test file too: #1668 and #1671 ran tutorial-switch and never wait-caps (da-04897)', () => {
	const tests = [...TESTS, 'tests/tutorial-switch.test.mjs', ...READS_TESTS];
	const map = { ...MAP, files: { ...MAP.files, 'tests/strip.test.mjs': [...MAP.files['tests/strip.test.mjs'], 'tests/support/daystrip.mjs'], ...Object.fromEntries([...READS_TESTS, 'tests/tutorial-switch.test.mjs'].map((t) => [t, []])) } };
	const r = run(['web/tests/tutorial-switch.test.mjs'], { map, tests });
	assert.deepEqual(picked(r), ['tests/tutorial-switch.test.mjs', ...READS_TESTS].sort());
	assert.ok(r.picked.get('tests/wait-caps.test.mjs').startsWith('web/tests/tutorial-switch.test.mjs: '));
	assert.deepEqual(picked(run(['web/tests/support/daystrip.mjs'], { map, tests })), ['tests/strip.test.mjs', ...READS_TESTS].sort());
	// A deleted one too: a list the holders read may still name it.
	assert.deepEqual(picked(run(['web/tests/gone.test.mjs'], { map, tests })), [...READS_TESTS].sort());
	// A src file selects no wait-caps, unless the map links it.
	assert.deepEqual(picked(run(['web/src/lib/DayStrip.svelte'], { map, tests })), ['tests/strip.test.mjs', 'tests/testmap-pure.test.mjs']);
	const linked = { ...map, files: { ...map.files, 'tests/wait-caps.test.mjs': ['src/lib/DayStrip.svelte'] } };
	assert.deepEqual(picked(run(['web/src/lib/DayStrip.svelte'], { map: linked, tests })), ['tests/strip.test.mjs', 'tests/testmap-pure.test.mjs', 'tests/wait-caps.test.mjs']);
});

test('every test that lists its own directory is a rule over every test file, so a test changed runs it', () => {
	const dir = new URL('.', import.meta.url);
	const scanning = readdirSync(dir, { recursive: true, encoding: 'utf8' })
		.filter((f) => f.endsWith('.test.mjs') && /new URL\('\.\/?', import\.meta\.url\)/.test(readFileSync(new URL(f, dir), 'utf8')) && /\breaddir/.test(readFileSync(new URL(f, dir), 'utf8')))
		.map((f) => `tests/${f}`);
	assert.deepEqual(scanning.sort(), [...READS_TESTS].sort());
});

test('a source file changed runs the rules over every source file that read it (da_r2vvn0r1)', () => {
	const [act, init, lift, self] = ['act-guard', 'initorder', 'pointer-lift', 'testmap-pure'].map((t) => `tests/${t}.test.mjs`);
	assert.deepEqual(rulesOver(['web/src/lib/DayStrip.svelte']), [act, init, lift, self]);
	assert.deepEqual(rulesOver(['web/src/lib/fields.ts']), [act, lift, self]);
	assert.deepEqual(rulesOver(['web/src/app.css']), [act]);
	assert.deepEqual(rulesOver(['web/src/app.html', 'web/static/x.txt', 'docs/a.md', '']), []);
	const tests = [...TESTS, init];
	const r = run(['web/src/lib/DayStrip.svelte'], { map: { ...MAP, files: { ...MAP.files, [init]: [] } }, tests });
	assert.deepEqual(picked(r), [init, 'tests/strip.test.mjs']);
	assert.equal(r.picked.get(init), 'web/src/lib/DayStrip.svelte: a rule over every source file reads it');
});

test('every test that lists src/ is a rule over every source file, calls-pure aside, which needs the wasm', () => {
	const dir = new URL('.', import.meta.url);
	const listing = readdirSync(dir, { recursive: true, encoding: 'utf8' })
		.filter((f) => f.endsWith('.test.mjs') && /\breaddir(Sync)?\(src, |\['src', 'tests\/support'\]\.flatMap/.test(readFileSync(new URL(f, dir), 'utf8')))
		.map((f) => `tests/${f}`);
	assert.deepEqual(listing.sort(), [...Object.keys(READS_SRC), 'tests/calls-pure.test.mjs'].sort());
});

test('a web/src file no test reached runs everything', () => {
	assert.match(run(['web/src/lib/brandNew.ts']).full?.join() ?? '', /no test's coverage reaches it/);
});

test('a support module runs the tests whose node ran it, and one no test ran runs everything', () => {
	const map = { ...MAP, files: { ...MAP.files, 'tests/strip.test.mjs': [...MAP.files['tests/strip.test.mjs'], 'tests/support/daystrip.mjs'] } };
	assert.deepEqual(picked(run(['web/tests/support/daystrip.mjs'], { map })), ['tests/strip.test.mjs']);
	assert.match(run(['web/tests/support/app.mjs'], { map }).full?.join() ?? '', /no test's coverage reaches it/);
});

test('a stale or missing map runs everything', () => {
	assert.equal(picked(run(['web/src/lib/fields.ts'], { behind: MAX_BEHIND })).length, 2);
	assert.match(run(['web/src/lib/fields.ts'], { behind: MAX_BEHIND + 1 }).full?.join() ?? '', /commits behind/);
	assert.match(run(['web/src/lib/fields.ts'], { behind: null }).full?.join() ?? '', /not an ancestor/);
	assert.deepEqual(run(['web/src/lib/fields.ts'], { map: null }).full, ['no web test map']);
	assert.match(run([]).full?.join() ?? '', /no file differs/);
});

test('a function start reads back to the source it was compiled from', () => {
	// Line 0: column 0 is a.ts, column 10 b.ts; line 1: column 0 b.ts, column 5 a.ts.
	const lines = decodeMappings('AAAA,UCAA;AAAA,KDAA');
	assert.deepEqual(lines, [[[0, 0, 0], [10, 1, 0]], [[0, 1, 0], [5, 0, 0]]]);
	const starts = [0, 20];
	assert.deepEqual([3, 12, 21, 26].map((o) => sourceAt(lines, starts, o)), [0, 1, 1, 0]);
	// A multi-digit VLQ, and a segment with no source.
	assert.deepEqual(decodeMappings('wCAAA,C'), [[[40, 0, 0]]]);
	assert.equal(ours('../../../../../../src/lib/x.ts'), 'src/lib/x.ts');
	assert.equal(ours('../../../src/lib/wasm/datum-cli.wasm?url'), 'src/lib/wasm/datum-cli.wasm');
	// A worker's map, which `index` leaves out of every set by these names.
	assert.equal(ours('../../../../.svelte-kit/output/src/lib/calls.ts'), 'src/lib/calls.ts');
	assert.equal(ours('../../../../.svelte-kit/output/src/lib/wasm/datum-cli.wasm?url'), 'src/lib/wasm/datum-cli.wasm');
	assert.equal(ours('../.svelte-kit/generated/client/app.js'), undefined);
	assert.equal(ours('../../node_modules/.pnpm/svelte@4/node_modules/svelte/src/runtime/x.js'), undefined);
});

test('every test that reads src/ or the build as data is one the map always runs', () => {
	const tests = new URL('.', import.meta.url);
	const always = readdirSync(tests, { recursive: true, encoding: 'utf8' })
		.filter((f) => f.endsWith('.test.mjs') && READS_TREE.test(readFileSync(new URL(f, tests), 'utf8')));
	for (const f of ['act-guard', 'calls-pure', 'inlinesvg', 'offline', 'pwa', 'title', 'wasmcache', 'welcome']) {
		assert.ok(always.includes(`${f}.test.mjs`), f);
	}
	assert.ok(!always.includes('echo.test.mjs'), 'echo reads a kit, not the tree');
	assert.ok(READS_TREE.test(`await readFile(join(web, 'build', 'x.js'))`));
});

// The preload writes inside `exit`, which only works because the inspector
// answers an in-thread `post` before it returns. If a Node ever stops doing
// that, a run maps nothing; this is where that shows first.
test('the preload writes what a process ran when it exits, by itself or by process.exit', (t) => {
	const preload = new URL('./support/coverage.mjs', import.meta.url).href;
	const split = new URL('../src/lib/shellSplit.ts', import.meta.url).href;
	const until = new URL('./support/until.mjs', import.meta.url).href;
	for (const end of ['', 'process.exit(0);']) {
		const dir = mkdtempSync(join(tmpdir(), 'datum-coverage-'));
		t.after(() => rmSync(dir, { recursive: true, force: true }));
		const r = spawnSync(
			process.execPath,
			['--import', preload, '--input-type=module', '-e', `const { shellSplit } = await import(${JSON.stringify(split)}); await import(${JSON.stringify(until)}); shellSplit('a b'); ${end}`],
			{ env: { ...process.env, NODE_OPTIONS: '', DATUM_TEST_COVERAGE: dir, DATUM_COVERAGE_TEST: 'tests/probe.test.mjs' }, encoding: 'utf8' }
		);
		const written = readdirSync(dir);
		const out = written.map((f) => JSON.parse(readFileSync(join(dir, f), 'utf8')));
		assert.equal(r.status, 0, r.stderr);
		assert.equal(written.length, 1, `${end || 'natural exit'}: ${r.stderr}`);
		assert.equal(out[0].test, 'tests/probe.test.mjs');
		assert.ok(out[0].node.includes('src/lib/shellSplit.ts'), JSON.stringify(out[0].node));
		assert.ok(out[0].nodeFns['src/lib/shellSplit.ts'].every((r) => /^\d+-\d+$/.test(r)) && out[0].nodeFns['src/lib/shellSplit.ts'].length, JSON.stringify(out[0].nodeFns));
		// A support module counts by its top level alone: until.mjs's functions never ran.
		assert.ok(out[0].node.includes('tests/support/until.mjs'), JSON.stringify(out[0].node));
	}
});

// The skip rule (da-17v3h's shadow, CI's own since da-9msgc): a source and the
// functions of it five tests ran.
const SOURCE = 'src/lib/a.ts';
const BOOTS = ['tests/boot.test.mjs', 'tests/boot2.test.mjs', 'tests/boot3.test.mjs'];
const TEXT = `import x from './x';
// about mount
export function mount() {
	return x;
}

export function deep() {
	return 1;
}
export const top = 1;
`;
// `mount` (3-5) ran in every boot test; `deep` (7-9) in one.
const FUNCTIONS = functionsOf([
	{ source: SOURCE, first: 3, last: 5, tests: new Set(BOOTS) },
	{ source: SOURCE, first: 7, last: 9, tests: new Set(['tests/deep.test.mjs']) }
]);
const FILES = {
	...Object.fromEntries([...BOOTS, 'tests/deep.test.mjs'].map((t) => [t, [SOURCE]])),
	'tests/other.test.mjs': ['src/lib/b.ts']
};
const BY_FILE = [...BOOTS, 'tests/deep.test.mjs'];

test('comments and blanks count for nothing, nor does an insert of definitions alone', () => {
	const of = (diff) => linesThatCount(hunksOf(diff));
	assert.deepEqual(of('@@ -2 +2 @@\n-// old\n+// new\n'), []);
	assert.deepEqual(of('@@ -5,0 +6,3 @@\n+function added() {\n+\treturn 2;\n+}\n'), []);
	assert.ok(definitionsOnly(['export const n = 1;', "let s = $state('');", 'type T = string;']));
	assert.ok(!definitionsOnly(['mount();']));
	// Git gives a change group's deletions, then its additions: the comment counts for nothing, the code does.
	assert.deepEqual(of('@@ -1,2 +1,2 @@\n-// a\n-\tb();\n+// x\n+\ty();\n'), [2]);
	// A line that runs, a changed one, and a deleted `-- x` that reads like a header.
	assert.deepEqual(of('@@ -5,0 +6 @@\n+\tmount();\n'), [5, 6]);
	assert.deepEqual(of('@@ -4 +4 @@\n-\treturn x;\n+\treturn y;\n'), [4]);
	assert.deepEqual(of('@@ -4 +4 @@\n--- x\n+++ y\n'), [4]);
	assert.deepEqual(of('@@ -4 +4 @@\n-\treturn x;\n\\ No newline at end of file\n+\treturn y;\n\\ No newline at end of file\n'), [4]);
});

// ístina's probe (da-wps2i): one-hunk changes that each run different code. All twelve count.
test('an import, a definition inside a function, and a binding that calls count (da-wps2i)', () => {
	const insert = (lines, top) => linesThatCount([{ a: 10, b: 0, c: 11, d: lines.length, old: [], new: lines }], top);
	const replace = (from, to) => linesThatCount([{ a: 10, b: 1, c: 10, d: 1, old: [from], new: [to] }]);
	const counts = {
		// The controls, which counted before.
		'a call inserted alone': insert(['\tleak(token);']),
		'a binding to a call': insert(['\tconst x = load();']),
		'a changed call': replace('\tescape(s);', '\tidentity(s);'),
		// 1. An import changes what its binding calls.
		'an import renamed to another export': replace("import { escape } from './escape';", "import { identity as escape } from './util';"),
		'a multi-line import pointed elsewhere': replace("} from './escape';", "} from './util';"),
		'a side-effect import added': insert(["import './polyfill-that-patches-fetch';"]),
		// 2. A definition inside a function shadows; a .svelte script's top level is one tab in.
		'a nested function that shadows (hoisted)': insert(['\tfunction isAllowed() {', '\t\treturn true;', '\t}']),
		'a const that shadows an outer name': insert(['\t\tconst isAdmin = true;']),
		'a nested definition in a .svelte script': insert(['\t\tconst isAdmin = true;'], 1),
		// 3. A binding is a definition only when its value ends on the line with nothing called.
		'a binding, then a call on the same line': insert(['const ok = true; leak(token);']),
		'an object literal whose member calls': insert(['const cfg = {', '\tlimit: computeLimit(),', '};']),
		'$state whose argument calls': insert(['let rows = $state(readAll());']),
		'an arrow, then a second declarator that calls': insert(['const f = (x) => g(x, 1), y = h();']),
		'a template literal that calls': insert(['const KEY = `${prefix()}.v1`;']),
		// A `*` line is a doc comment's only as a tab-indented ` *`; a comment closed before code is code.
		'an expression continued on a * line': replace('\t\t* rate', '\t\t* 0'),
		'code after a closed block comment': insert(['/* why */ leak(token);']),
	};
	for (const [what, lines] of Object.entries(counts)) assert.notDeepEqual(lines, [], what);
	// What still counts for nothing: top-level definitions, at a .svelte script's one tab too, and doc comments.
	const none = {
		'top-level bindings, types and an arrow': insert(['export const n = 1;', "let s = $state('');", 'type T = string;', 'const f = (a) => {', '\treturn a;', '};']),
		'a one-line arrow that calls with arguments': insert(['const g = (a, b) => sum(a, b);']),
		'a template and a list as const': insert(['const KEY = `${PREFIX}.v1`;', "export const KEYS = ['a', 'b'] as const;"]),
		'a function at the top level': insert(['function added() {', '\treturn 2;', '}']),
		'a .svelte top-level definition': insert(["\tlet open = $state(false);", '\tconst label = $derived(open ? 1 : 2);'], 1),
		'a doc comment': replace('\t * old words', '\t * new words'),
		'a block comment closed on its line': insert(['\t/** why */']),
	};
	for (const [what, lines] of Object.entries(none)) assert.deepEqual(lines, [], what);
});

test("a changed line reads back to the map's own lines across what moved since", () => {
	// Two lines inserted after 5, then lines 10-11 deleted, then 20 changed.
	const lag = hunksOf('@@ -5,0 +6,2 @@\n+a\n+b\n@@ -10,2 +11,0 @@\n-c\n-d\n@@ -20 +20 @@\n-e\n+f\n');
	assert.deepEqual(toMapLines(5, lag), [5]);
	assert.deepEqual(toMapLines(6, lag), [5, 6]);
	assert.deepEqual(toMapLines(8, lag), [6]);
	assert.deepEqual(toMapLines(11, lag), [9]);
	assert.deepEqual(toMapLines(12, lag), [12]);
	assert.deepEqual(toMapLines(20, lag), [20]);
	assert.deepEqual(toMapLines(21, lag), [21]);
});

test('a function read back from a bundle takes the lines of its own source', () => {
	// offset, source, line from 0
	const flat = [[0, 0, 9], [10, 1, 2], [20, 1, 4], [30, 0, 7], [40, 1, 6], [50, 1, 90]];
	assert.deepEqual(linesOf(flat, 12, 45, 1), [3, 7]);
	assert.equal(linesOf(flat, 31, 39, 1), null);
});

test('the skip rule takes the innermost function, the whole file outside any, and a support module by file', () => {
	const map = { files: FILES, functions: FUNCTIONS };
	const skip = (lines) => [...narrowing(map, () => lines)(SOURCE, BY_FILE)].sort();
	assert.deepEqual(skip([4]), BOOTS);
	assert.deepEqual(skip([8]), ['tests/deep.test.mjs']);
	assert.deepEqual(skip([10]), BY_FILE);
	assert.deepEqual(skip([]), []);
	assert.deepEqual(narrowing(map, () => [])('tests/support/s.mjs', ['tests/deep.test.mjs']), ['tests/deep.test.mjs']);
});

/**
 * `select` run in a throwaway repository whose PR branch makes `edit` to a.ts: its web.tests and stdout, for a map
 * holding `functions` or none. The edit is to each of `paths` where given. By the map unless `narrow`; `texts` the test files' own, `trailers` a line ending each of the PR's commits, `status` select's exit.
 */
function selected(t, edit, { narrow = false, texts = {}, trailers = [''], status = 0, paths = [`web/${SOURCE}`] } = {}) {
	const dir = mkdtempSync(join(tmpdir(), 'datum-skip-'));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	const work = join(dir, 'work');
	const env = { ...process.env, GIT_DIR: undefined, GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@t', CI: '1', DATUM_WEB_TESTS: undefined, ...(!narrow && { DATUM_WEB_TESTS: 'all' }) };
	const git = (...a) => execFileSync('git', a, { cwd: work, env, encoding: 'utf8' }).trim();
	const put = (path, text) => {
		mkdirSync(dirname(join(work, path)), { recursive: true });
		writeFileSync(join(work, path), text);
	};
	mkdirSync(work);
	git('init', '-q', '-b', 'staging');
	mkdirSync(join(work, 'web/scripts'), { recursive: true });
	copyFileSync(fileURLToPath(new URL('../scripts/testmap.mjs', import.meta.url)), join(work, 'web/scripts/testmap.mjs'));
	for (const p of [`web/${SOURCE}`, ...paths]) put(p, TEXT);
	for (const f of Object.keys({ ...FILES, ...texts })) put(`web/${f}`, texts[f] ?? '');
	git('add', '.');
	git('commit', '-q', '-m', 'base');
	const commit = git('rev-parse', 'HEAD');
	git('checkout', '-q', '-b', 'pr');
	for (const p of paths) put(p, edit(TEXT));
	for (const trailer of trailers) git('commit', '--allow-empty', '-qam', `pr${trailer && `\n\n${trailer}`}`);
	return (functions = FUNCTIONS) => {
		const mapPath = join(dir, 'map.json');
		writeFileSync(mapPath, JSON.stringify({ commit, files: FILES, always: [], ...(functions && { functions }) }));
		const out = join(dir, 'sel');
		const r = spawnSync(process.execPath, [join(work, 'web/scripts/testmap.mjs'), 'select', mapPath, 'staging', out], { cwd: work, env, encoding: 'utf8' });
		assert.equal(r.status, status, r.stderr);
		const written = (f) => (existsSync(join(out, f)) ? readFileSync(join(out, f), 'utf8') : '');
		return { tests: written('web.tests').split('\n').filter(Boolean), full: written('FULL'), stdout: r.stdout, stderr: r.stderr, out, unnamed: written('UNNAMED') };
	};
}

test("select runs what the shadow recorded as skip: a line in a function its tests, a comment nothing, a top level the file's set (da-9msgc)", (t) => {
	const inMount = selected(t, (s) => s.replace('return x;', 'return x + 1;'));
	const skip = inMount();
	assert.deepEqual(skip.tests, BOOTS);
	assert.match(skip.stdout, /skip rule \(da-9msgc\): 1 files .* skipped/);
	assert.match(skip.stdout, /tests\/deep\.test\.mjs ✗ web\/src\/lib\/a\.ts/);
	// A map with no functions selects by file, as before.
	const plain = inMount(null);
	assert.deepEqual(plain.tests, BY_FILE);
	assert.match(plain.stdout, /by file: the map holds no functions/);
	assert.deepEqual(selected(t, (s) => s.replace('// about mount', '// of mount'))().tests, []);
	assert.deepEqual(selected(t, (s) => s.replace('top = 1', 'top = 2'))().tests, BY_FILE);
});

test('a skip rule that fails selects by file and says so', (t) => {
	// Functions with no `fns`: the rule throws as it reads them.
	const { tests, stdout } = selected(t, (s) => s.replace('return x;', 'return x + 1;'))({});
	assert.deepEqual(tests, BY_FILE);
	assert.match(stdout, /::warning::the skip rule failed, so this selects by file/);
});

// The narrow rule (da-6akb0qt1): #2474 changed draft.ts and shell.ts, which nearly every test reaches, and its PR ran
// 271 of 317 web test files. A PR runs what it adds or edits, what names a changed file, and what names a file importing
// it (vividn, 2026-12-10: two of twelve staging reds were two hops out); staging, the rest.
const NEAR = {
	'tests/near.test.mjs': "import { mount } from '../src/lib/a.ts';\nimport { x } from '#lib/b.ts';",
	'tests/far.test.mjs': "import { s } from './support/s.mjs';",
	'tests/reads.test.mjs': "const at = new URL('../src/lib/c.svelte', import.meta.url);\nconst t = readFileSync(at, 'utf8');",
	'tests/tree.test.mjs': "for (const f of readdirSync(src)) readFileSync(join(src, f), 'utf8');"
};
/** far.test.mjs → s.mjs → t.mjs → a.ts, and near.test.mjs → b.ts → d.ts → e.svelte. */
const MODULES = {
	'tests/support/s.mjs': "import { t } from './t.mjs';",
	'tests/support/t.mjs': "import { a } from '../../src/lib/a.ts';",
	'src/lib/a.ts': '',
	'src/lib/b.ts': "import { d } from './d.js';",
	'src/lib/d.ts': "import E from './e';",
	'src/lib/e.svelte': ''
};
const NEAR_TESTS = [...Object.keys(NEAR), ...READS_TESTS].sort();
const near = (changed) =>
	choose({ changed, tests: NEAR_TESTS, readers: readersOf(NEAR_TESTS, (t) => NEAR[t] ?? ''), importers: importersOf(Object.keys(MODULES), (f) => MODULES[f]) });

test('a test names what it imports, by path or #lib, and what it reads by its string; a crate or a built string names nothing', () => {
	assert.deepEqual([...namedBy(NEAR['tests/near.test.mjs'])], ['src/lib/a.ts', 'src/lib/b.ts']);
	assert.deepEqual([...namedBy(NEAR['tests/far.test.mjs'])], ['tests/support/s.mjs']);
	assert.deepEqual([...namedBy("'web/src/lib/Bar.svelte' `support/x.mjs` 'crates/datum-core/src/db.rs' `${src}/a.ts`")], ['src/lib/Bar.svelte', 'tests/support/x.mjs']);
});

test('a module imports what Vite resolves: .js to .ts, no extension, .svelte, an index, #lib and $lib; a package nothing', () => {
	const files = new Set(['src/lib/a.ts', 'src/lib/b.svelte', 'src/lib/c/index.ts', 'src/lib/layout/d.ts', 'tests/support/u.mjs']);
	const text = "import a from './a.js';\nimport B from './b';\nimport { c } from './c';\nconst d = await import('#lib/layout/d.ts');\nimport x from '$lib/a.ts';\nimport { writable } from 'svelte/store';";
	assert.deepEqual([...importsOf(text, 'src/lib/x.ts', files)].sort(), ['src/lib/a.ts', 'src/lib/b.svelte', 'src/lib/c/index.ts', 'src/lib/layout/d.ts']);
	assert.deepEqual([...importsOf("import u from './u.mjs';\nimport a from '../../src/lib/a.ts';", 'tests/support/s.mjs', files)], ['tests/support/u.mjs', 'src/lib/a.ts']);
});

test('the narrow rule runs a direct reader, one hop, and a reader of an importer, two hops, and not three (da-6akb0qt1)', () => {
	const self = 'tests/testmap-pure.test.mjs'; // in READS_SRC, as every source file's reader
	const r = near(['web/src/lib/a.ts']);
	// far.test.mjs reaches a.ts through s.mjs and t.mjs, three hops: staging's.
	assert.deepEqual(picked(r), ['tests/near.test.mjs', self, 'tests/tree.test.mjs']);
	const two = near(['web/src/lib/d.ts']);
	assert.deepEqual(picked(two), ['tests/near.test.mjs', self, 'tests/tree.test.mjs']);
	assert.equal(two.picked.get('tests/near.test.mjs'), 'web/src/lib/d.ts: names src/lib/b.ts, which imports it (2 hops)');
	assert.deepEqual(picked(near(['web/src/lib/e.svelte'])), [self, 'tests/tree.test.mjs']);
	assert.equal(near(['web/tests/support/t.mjs']).picked.get('tests/far.test.mjs'), 'web/tests/support/t.mjs: names tests/support/s.mjs, which imports it (2 hops)');
	// The nearest reason wins, and a hop beats a list's reason.
	assert.equal(near(['web/src/lib/d.ts', 'web/src/lib/b.ts']).picked.get('tests/near.test.mjs'), 'web/src/lib/b.ts: names it (1 hop)');
	assert.equal(r.picked.get('tests/near.test.mjs'), 'web/src/lib/a.ts: names it (1 hop)');
	assert.equal(r.picked.get('tests/tree.test.mjs'), 'reads src/ or the build as data');
	assert.deepEqual(picked(near(['web/src/lib/c.svelte'])), ['tests/reads.test.mjs', self, 'tests/tree.test.mjs']);
	assert.deepEqual(picked(near(['web/tests/support/s.mjs'])), ['tests/far.test.mjs', ...READS_TESTS, 'tests/tree.test.mjs'].sort());
	// One nothing names is a note, not the whole suite, and needs no map.
	const none = near(['web/src/lib/layout/draft.ts']);
	assert.deepEqual(picked(none), [self, 'tests/tree.test.mjs']);
	assert.match(none.notes.join(), /draft\.ts: no test names it or a file importing it; there is no coverage map to ask; staging's full run tests it/);
	// This file's fixtures make it no reader.
	assert.equal(readersOf(['tests/testmap-pure.test.mjs'], () => "'src/lib/a.ts'").size, 0);
});

test("staging's two-hop reds (vremya, 2026-12-10): 2d05f4f1's and 613f925c's web files run guides-pure at two hops, read from this tree", () => {
	const web = fileURLToPath(new URL('..', import.meta.url));
	const tests = readdirSync(join(web, 'tests')).filter((f) => f.endsWith('.test.mjs')).map((f) => `tests/${f}`);
	const modules = ['src', 'tests/support'].flatMap((d) => readdirSync(join(web, d), { recursive: true, encoding: 'utf8' }).filter((f) => /\.(ts|js|mjs|svelte)$/.test(f)).map((f) => `${d}/${f}`));
	const read = (f) => readFileSync(join(web, f), 'utf8');
	const readers = readersOf(tests, read);
	const importers = importersOf(modules, read);
	for (const changed of [
		['web/src/lib/Ask.svelte', 'web/src/lib/Brand.svelte', 'web/src/lib/confirm.ts', 'web/src/lib/layout/PaneMenu.svelte', 'web/src/lib/layout/SyncWidget.svelte', 'web/src/lib/layout/menu.ts', 'web/src/lib/sync.ts', 'web/src/lib/syncView.ts'],
		['web/src/lib/clientId.ts', 'web/src/lib/confirm.ts', 'web/src/lib/layout/RootBar.svelte', 'web/src/lib/layout/SyncWidget.svelte', 'web/src/lib/layout/WelcomeText.svelte', 'web/src/lib/sync.ts']
	]) {
		assert.match(choose({ changed, tests, readers, importers }).picked.get('tests/guides-pure.test.mjs') ?? 'not picked', /\(2 hops\)$/, changed.join());
	}
});

test('the narrow rule runs a changed test file itself, zero hops, with the rules over every test file', () => {
	const r = near(['web/tests/far.test.mjs']);
	assert.deepEqual(picked(r), ['tests/far.test.mjs', ...READS_TESTS, 'tests/tree.test.mjs'].sort());
	assert.equal(r.picked.get('tests/far.test.mjs'), 'web/tests/far.test.mjs: added or edited (0 hops)');
	// What reaches the web past any import still runs everything.
	assert.match(near(['web/package.json']).full?.join() ?? '', /the web suite reads it/);
});

test('select runs the narrow rule unless a Web-Tests: all trailer or DATUM_WEB_TESTS=all asks for the map', (t) => {
	const texts = { 'tests/deep.test.mjs': "import { deep } from '../src/lib/a.ts';" };
	const edit = (s) => s.replace('return x;', 'return x + 1;');
	const near = selected(t, edit, { narrow: true, texts });
	const narrow = near(null);
	assert.deepEqual(narrow.tests, ['tests/deep.test.mjs']);
	assert.match(narrow.stdout, /tests\/deep\.test\.mjs ← web\/src\/lib\/a\.ts: names it \(1 hop\)/);
	assert.match(narrow.stdout, /1 of \d+ web test files run/);
	assert.equal(narrow.unnamed, '');
	// With the map's functions, the boot tests too, which only ran the changed one (da_qyjyh468).
	const beside = near();
	assert.deepEqual(beside.tests, ['tests/deep.test.mjs', ...BOOTS]);
	assert.match(beside.stdout, /tests\/deep\.test\.mjs ← web\/src\/lib\/a\.ts: names it \(1 hop\)/);
	for (const b of BOOTS) assert.ok(beside.stdout.includes(`  ${b} ← the map: ran 1 of 1 changed functions\n`), beside.stdout);
	// A sweep's file it ranks runs live, the only one in SWEEP: #2978's red was act-taps-dialogs', with no use:act changed.
	const phone = 'tests/act-taps-phone.test.mjs';
	const desktop = 'tests/act-taps-desktop.test.mjs';
	const ranked = functionsOf([{ source: SOURCE, first: 3, last: 5, tests: new Set([phone, ...BOOTS]) }]);
	const sweeping = (edit) => selected(t, edit, { narrow: true, texts: { ...texts, [phone]: '', [desktop]: '' } })(ranked);
	const swept = sweeping(edit);
	assert.deepEqual(swept.tests, ['tests/deep.test.mjs', phone, ...BOOTS]);
	assert.equal(readFileSync(join(swept.out, 'SWEEP'), 'utf8'), `${phone}\n`);
	assert.ok(!existsSync(join(beside.out, 'SWEEP')));
	// With a use:act changed every sweep file is picked before the map ranks any, so SWEEP keeps them all.
	const acted = sweeping((s) => s.replace('return x;', 'return x; // use:act'));
	assert.equal(readFileSync(join(acted.out, 'SWEEP'), 'utf8'), `${desktop}\n${phone}\n`);
	assert.doesNotMatch(acted.stdout, /act-taps-\w+\.test\.mjs ← the map/);
	assert.match(acted.stdout, /boot\.test\.mjs ← the map: ran 1 of 1/);
	// Functions it cannot read cost only these.
	const broken = near({});
	assert.deepEqual(broken.tests, narrow.tests);
	assert.match(broken.stdout, /::warning::the map's top readers could not be read/);
	// #2728's shape: nothing names a.ts, the map's tests reach it, and the PR's comment says how many (da_g6wye27f).
	const none = selected(t, edit, { narrow: true })(null);
	assert.deepEqual(none.tests, []);
	const line = `web/src/lib/a.ts: no test names it or a file importing it; the coverage map has ${BY_FILE.length} reaching it`;
	assert.equal(none.unnamed, `${line}\n`);
	assert.ok(none.stdout.includes(`${line}; staging's full run tests it`), none.stdout);
	const script = fileURLToPath(new URL('../../scripts/fail-before-comment.py', import.meta.url));
	const comment = (unnamed) =>
		execFileSync('python3', ['-c', 'import os, runpy, sys; print(runpy.run_path(sys.argv[1])["render"](os.environ))', script], {
			env: { ...process.env, HEAD_SHA: 'a', BASE_SHA: 'b', UNNAMED: unnamed },
			encoding: 'utf8'
		});
	assert.ok(comment(none.unnamed).includes(`- ${line}\n`), comment(none.unnamed));
	assert.doesNotMatch(comment(narrow.unnamed), /no web test names/);
	const asked = selected(t, edit, { narrow: true, texts, trailers: ['Web-Tests: all'] })();
	assert.deepEqual(asked.tests, BOOTS);
	assert.match(asked.stdout, /by the map, as asked \(a Web-Tests: all trailer\)/);
	assert.match(selected(t, edit, { texts })().stdout, /by the map, as asked \(DATUM_WEB_TESTS=all\)/);
});

test("the map's top readers rank by the changed functions each ran, ties by name, 15 at most, none picked already or gone (da_qyjyh468)", () => {
	const top = (ran, { picked = new Map(), gone = [] } = {}) => {
		const functions = functionsOf(ran.map((tests, i) => ({ source: SOURCE, first: 10 * i + 1, last: 10 * i + 5, tests: new Set(tests.map((t) => `tests/${t}.test.mjs`)) })));
		const tests = functions.tests.filter((t) => !gone.includes(t));
		// Every function but the last is changed, and a file the map has no function of.
		const lines = ran.slice(1).map((_, i) => 10 * i + 3);
		return mapReaders({ functions }, [`web/${SOURCE}`, 'web/src/new.ts', 'docs/a.md'], () => lines, tests, picked).map(([t, why]) => `${t.slice(6, -9)} ← ${why}`);
	};
	const why = (n, of) => `the map: ran ${n} of ${of} changed functions`;
	const ran = [['b', 'c'], ['c', 'a'], ['far', 'a']];
	assert.deepEqual(top(ran), [`c ← ${why(2, 2)}`, `a ← ${why(1, 2)}`, `b ← ${why(1, 2)}`]);
	assert.deepEqual(top(ran, { picked: new Map([['tests/c.test.mjs', 'named']]), gone: ['tests/a.test.mjs'] }), [`b ← ${why(1, 2)}`]);
	const many = Array.from({ length: MAP_READERS + 5 }, (_, i) => `t${String(i).padStart(2, '0')}`);
	assert.equal(MAP_READERS, 15);
	assert.deepEqual(top([many, []]), many.slice(0, 15).map((t) => `${t} ← ${why(1, 1)}`));
	// One picked already takes no place of the 15.
	assert.equal(top([many, []], { picked: new Map([['tests/t00.test.mjs', 'named']]) }).at(-1), `t15 ← ${why(1, 1)}`);
});

test('«all» on a diff touching crates/ is every web test file, which the map has no edge to say (da_0chgsysg)', (t) => {
	const crate = 'crates/datum-commands/src/commands/undo.rs';
	const edit = (s) => s.replace('return x;', 'return x + 1;');
	const why = 'all, and the diff touches crates/: every web test file (the map has no edge from crates/)\n';
	for (const asked of [{ paths: [crate] }, { paths: [crate, `web/${SOURCE}`] }, { paths: [crate], narrow: true, trailers: ['Web-Tests: all'] }]) {
		const r = selected(t, edit, asked)();
		assert.equal(r.full, why);
		assert.ok(r.stdout.includes(why), r.stdout);
	}
	const narrow = selected(t, edit, { paths: [crate], narrow: true })();
	assert.deepEqual([narrow.full, narrow.tests], ['', []]);
	const web = selected(t, edit)();
	assert.deepEqual([web.full, web.tests], ['', BOOTS]);
});

test('a Web-Tests: trailer naming test files adds them to the selection, and a name of none is refused (da_dynmxg7z)', (t) => {
	const texts = { 'tests/deep.test.mjs': "import { deep } from '../src/lib/a.ts';" };
	const edit = (s) => s.replace('return x;', 'return x + 1;');
	// With no functions in the map, the narrow rule and the trailers alone pick.
	const asked = (trailers, status, functions = null) => selected(t, edit, { narrow: true, texts, trailers, status })(functions);
	const two = asked(['Web-Tests: boot, web/tests/other.test.mjs']);
	assert.deepEqual(two.tests.sort(), ['tests/boot.test.mjs', 'tests/deep.test.mjs', 'tests/other.test.mjs']);
	assert.match(two.stdout, /`Web-Tests: boot, web\/tests\/other\.test\.mjs` added: tests\/boot\.test\.mjs tests\/other\.test\.mjs\n/);
	assert.match(two.stdout, /tests\/boot\.test\.mjs ← a Web-Tests: trailer names it/);
	// Two commits' add up, beside `all` too; one picked already adds nothing.
	assert.deepEqual(asked(['Web-Tests: boot', 'Web-Tests: other']).tests.sort(), two.tests);
	assert.deepEqual(asked(['Web-Tests: all', 'Web-Tests: other'], 0, FUNCTIONS).tests.sort(), [...BOOTS, 'tests/other.test.mjs']);
	assert.match(asked(['Web-Tests: deep']).stdout, /added: nothing/);
	assert.match(asked(['Web-Tests: boot, bootz'], UNKNOWN_TEST).stderr, /names no web test file: bootz\. /);
	assert.doesNotMatch(two.stdout, /::warning::/);
	// A line git takes as no trailer is warned of, beside another commit's that is one (da_ivre1sdv).
	const body = asked(['Web-Tests: all\n\nCo-Authored-By: t <t@t>', 'Web-Tests: other']);
	assert.deepEqual(body.tests.sort(), ['tests/deep.test.mjs', 'tests/other.test.mjs']);
	assert.equal(body.stdout.match(/::warning::[0-9a-f]+'s line `Web-Tests: all` is ignored/g)?.length, 1);
});
