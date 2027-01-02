// The web test map (da-e0gtq), da-fnt3v's Rust map for the web suite: a PR
// runs only the web test files whose coverage reaches its change.
//
//   node scripts/testmap.mjs index RAW_DIR OUT.json
//   node scripts/testmap.mjs select MAP.json BASE OUT_DIR
//
// `index` reads one instrumented run (`DATUM_TEST_COVERAGE=RAW_DIR pnpm
// test`, tests/support/coverage.mjs) into `{commit, files: {test: [source,
// …]}, always}`. A test reaches a source file when a function compiled from
// it RAN: in node by its URL, in the browser by the function's first byte
// read back through the build's source maps. A module's top level counts for
// nothing, since in a bundle it runs for every test; so, as in the Rust map,
// a change to a value at a module's top level selects the tests that ran a
// function OF THAT FILE, not those that read the value from elsewhere, and
// staging's full run is what catches that. A source a worker bundles is left
// out (workers are not recorded), so a change to it runs everything. `always`
// is every test that reads `src/` or the build as data, which no coverage
// sees. A `tests/support/` module is reached by the tests whose node ran any
// of it, its top level too, since node loads it alone (da-icb7g).
//
// `select` reads a PR's changed files against the map and writes the test
// files to run, one per line, to OUT_DIR/web.tests, or OUT_DIR/FULL with
// why everything runs. A `web/src/` or `web/tests/support/` file selects the
// tests whose set has it, and a test file added or edited selects itself;
// any test or support file changed selects READS_TESTS too, the rules over
// every test file, and a source file those of READS_SRC that read it;
// every test the map does not know runs. A crate's file selects nothing:
// staging's full run tests what it does to the web. A migration selects
// UPGRADE_TESTS, a change to datum.day's sync store SYNC_TESTS and CHAIN_TESTS (da-33tn8), a
// doc DOC_READERS (da-ptjm7), and beside nothing else the web reads, only them, with no need of the map
// (da-ako1r). Any `web/src/` change runs WHOLE_PAGE beside its selection, a `docs/` one READS_BUILD. A `use:act` line added or taken out under web/src, a sweep
// test or the default layout (SWEPT) runs the double-outline sweep's files, the sweep live (da-isvl4), listed in
// OUT_DIR/SWEEP, beside FULL too; one the map ranks (MAP_READERS, below) runs live alone. Everything runs for any
// other change that can reach the web, a `web/src/` or support file no set
// holds, or a map missing or more than MAX_BEHIND commits behind the base.
//
// Where the map holds `functions`, each function's source lines and the tests
// that ran it, a `web/src/` file selects by its changed lines (the `skip` rule,
// da-17v3h, da-9msgc): a line selects the tests that ran the innermost function
// around it, or the file's whole set outside every function (a top level, a
// `<style>`), and a comment or blank line, or an insert that only adds
// definitions at a module's top level, selects nothing. The last is a regex, not a parser. `select`
// names each file the rule left out of what the file's set would have run.
// Measured in shadow from 2026-10-31 to 11-16 (the `testmap-shadow` branch's
// `runs/`, one record a PR run): of 72 red runs it would have let 7 go green,
// all flakes. A narrower rule, `narrow`, would have let two real breaks
// through, and was dropped.
//
// A PR runs the NARROW rule (da-6akb0qt1), not the map: the test files it adds
// or edits (0 hops), those that name a changed `web/src/` or `tests/support/`
// file directly, by an import or a path read (1 hop, `readersOf`), those that
// read src/ or the build as data (READS_TREE), and the rules and lists above.
// A test naming a file that imports the changed one runs too (2 hops,
// `importersOf`; vividn, 2026-12-10: two of twelve staging reds were exactly
// two hops out). Three hops or more run on staging's full suite, but for the MAP_READERS
// test files the map says ran the most of the changed functions (`mapReaders`, da_qyjyh468:
// a test that only taps and reads the page names no source file). A changed file with
// neither is named on the PR with the map's count of the tests reaching it
// (OUT_DIR/UNNAMED, scripts/fail-before-comment.py), so a reviewer can ask for
// the map: #2728 broke two of CliEntry.svelte's 121 on staging (da_g6wye27f).
// #2474 changed draft.ts and shell.ts, and the map ran 271 of 317 files. The
// map's selection stays the escape: a `Web-Tests: all` trailer on a commit of
// the PR, or DATUM_WEB_TESTS=all (ci.yml sets it for the `web-tests/all` label).
// The map has no edge from crates/, so with a crates/ file changed too either
// writes FULL (da_0chgsysg).
// Between the two, a trailer naming test files (`Web-Tests: daystrip, nowpoint`,
// or `web/tests/daystrip.test.mjs`) adds them to the selection (da_dynmxg7z);
// every commit's trailers add up, and a name no test file has is refused, with
// the exit code UNKNOWN_TEST.

import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

// 25 is past the worst lag vremya measured on the two-hour timer, 21 commits on
// 10-19, where 10 sent 18 of 94 long PR runs to the whole suite (da-eqjzg,
// da-reck6). Keep xtask/src/testmap.rs's equal.
export const MAX_BEHIND = 25;

/** `select`'s exit code for a `Web-Tests:` trailer naming no test file, which mq-check.sh and ci.yml fail on. */
export const UNKNOWN_TEST = 20;

/** Changed paths no web test reads: the docs, xtask, the repo's own scripts, markdown. */
const NOT_WEB = /^(docs|xtask|scripts)\/|\.md$/;
/**
 * A crate's file but the CLI fixtures dbio.test.mjs reads: the CLI module is
 * built from it, and a PR's web run leaves what that changes to staging's full
 * run, as a PR changing crates/ alone runs no web suite (da-q587o).
 */
const CRATE = /^crates\/(?!datum-cli\/tests\/fixtures\/)/;
/** What a schema bump changes: the next open of every file, in the browser too. ci.yml's WEB and mq-check.sh's `web` name it as well. */
const MIGRATION = /^crates\/datum-core\/src\/migrations\//;
/** The web test files that upgrade a database file. `testmap-pure.test.mjs` holds any test moving a file's schema back to this list. */
export const UPGRADE_TESTS = ['tests/first-paint.test.mjs'];
/** What datum.day's sync store runs as wasm: the wire crate, core's sync, and the sync commands the store runs. ci.yml's WEB and mq-check.sh's `web` name it as well. */
const SYNC = /^crates\/(datum-sync-wire\/src\/|datum-core\/src\/db\/sync|datum-commands\/src\/commands\/sync)/;
/** The web test files that start a relay (`startRelay`, tests/support/sync.mjs), so sync through the store. `testmap-pure.test.mjs` holds any test starting one to this list. */
export const SYNC_TESTS = [
	'tests/collect-actions.test.mjs',
	'tests/dbrename.test.mjs',
	'tests/factoryreset.test.mjs',
	'tests/joinchoice.test.mjs',
	'tests/layoutsync.test.mjs',
	'tests/purgescrollback.test.mjs',
	'tests/purgewords-cli.test.mjs',
	'tests/reopen.test.mjs',
	'tests/signout.test.mjs',
	'tests/sync-kept.test.mjs',
	'tests/sync-legs.test.mjs',
	'tests/sync-native.test.mjs',
	'tests/sync-orphans.test.mjs',
	'tests/sync-tabs-leader.test.mjs',
	'tests/sync-tabs.test.mjs',
	'tests/sync.test.mjs',
	'tests/syncactions-leave.test.mjs',
	'tests/syncactions-purge.test.mjs',
	'tests/syncaccount.test.mjs',
	'tests/syncactions.test.mjs',
	'tests/syncagent.test.mjs',
	'tests/syncapplying.test.mjs',
	'tests/syncgate.test.mjs',
	'tests/syncpeers.test.mjs',
	'tests/syncfirefox.test.mjs',
	'tests/syncfirst.test.mjs',
	'tests/syncgrid.test.mjs',
	'tests/syncguide.test.mjs',
	'tests/syncstall.test.mjs',
	'tests/syncjoin.test.mjs',
	'tests/synclogin.test.mjs',
	'tests/syncoffer.test.mjs',
	'tests/syncopens.test.mjs',
	'tests/syncpause.test.mjs',
	'tests/syncreload.test.mjs',
	'tests/syncshare.test.mjs',
	'tests/syncunread.test.mjs',
	'tests/syncunsynced.test.mjs',
	'tests/upgradesync.test.mjs',
	'tests/welcome.test.mjs'
];
/** A test running a chain command with no relay: `sync chain`, a handshake, a held join, a seeded chain's file, or a support helper running one (da_mctc0zn5). */
export const CHAINS = /sync chain|['"]sync['"], *['"](?:chain|handshake|pending-join|new-invite)['"]|_chain\.sql|\b(?:openChain|pairWith|members)\(/;
/** The web test files outside SYNC_TESTS that match CHAINS: #2645 changed `standing()` and staging alone ran calls-pure, first-paint and sync-fit. `testmap-pure.test.mjs` holds the list to the files. */
export const CHAIN_TESTS = [
	'tests/calls-pure.test.mjs',
	'tests/dbio.test.mjs',
	'tests/dbquery.test.mjs',
	'tests/devicename-pure.test.mjs',
	'tests/first-paint.test.mjs',
	'tests/joinchoice-pure.test.mjs',
	'tests/maskticket-pure.test.mjs',
	'tests/passkeyoffer.test.mjs',
	'tests/places.test.mjs',
	'tests/question.test.mjs',
	'tests/scrollback.test.mjs',
	'tests/secretscrollback.test.mjs',
	'tests/sync-fit.test.mjs',
	'tests/syncdevice.test.mjs',
	'tests/syncs-pure.test.mjs',
	'tests/syncvault.test.mjs',
	'tests/syncwidget.test.mjs',
	'tests/vaultsync-pure.test.mjs'
];
/**
 * The docs a web test reads, which no coverage sees (da-ptjm7): #2442 changed docs/sync.md, and only
 * staging's guides-pure caught its retired word. Some read them with fs as they run, the rest through the
 * docs widget, which bundles docs/ (`?raw`, the svg and png beside them) into the app.
 */
const DOCS = /^(docs\/.*\.(md|svg|png)|AGENTS\.md)$/;
/** The web test files that read DOCS. `testmap-pure.test.mjs` holds any test naming a doc's path or a `data-doc` to this list. */
export const DOC_READERS = [
	'tests/demos.test.mjs',
	'tests/docs.test.mjs',
	'tests/guides-pure.test.mjs',
	'tests/markdown-pure.test.mjs',
	'tests/syncguide.test.mjs',
	'tests/themed-buttons.test.mjs',
	'tests/welcome.test.mjs',
	'tests/widget-tour.test.mjs'
];
/**
 * The whole-page tests (da_0m700k3c), which no import reaches. READS_PAGE reads every word, title, label and
 * placeholder a page draws, so any component's text can break it: #2519 changed a label, ran green, and staging's
 * vocabulary.test.mjs went red. READS_BUILD reads every file of a production build, which bundles docs/ too
 * (DocsWidget.svelte): #2523, docs alone, turned staging's prodlevers red. `testmap-pure.test.mjs` holds any test
 * reading the page's text and its `[title]`s to READS_PAGE, and any building the app and reading all it emits to
 * READS_BUILD.
 */
export const READS_PAGE = ['tests/vocabulary.test.mjs'];
export const READS_BUILD = ['tests/prodlevers.test.mjs'];
export const WHOLE_PAGE = [...READS_PAGE, ...READS_BUILD];
/** The paths that reach a web test past the map, and the web tests each runs (da-ako1r, da-33tn8, da-ptjm7). */
const REACHES = [
	[MIGRATION, UPGRADE_TESTS, 'a migration'],
	[SYNC, [...SYNC_TESTS, ...CHAIN_TESTS], "datum.day's sync store"],
	[DOCS, DOC_READERS, 'a doc a web test reads'],
	[/^web\/src\//, READS_PAGE, 'a whole-page test reads every word it draws'],
	[/^(web\/src|docs)\//, READS_BUILD, 'a whole-page test reads the whole production build']
];
/**
 * The double-outline sweep's files (`tests/support/taps.mjs`): staging's alone, and a PR's that changes a `use:act`
 * (da-isvl4), one of them, or the default trees they walk (da_enr04zvr: #2707 moved a tab and only staging saw it).
 */
export const SWEEP = /^tests\/act-taps-[^/]*\.test\.mjs$/;
/** The files whose change runs the sweep, beside a `use:act` line: the sweep's own and the trees it walks. */
const SWEPT = [[/^web\/tests\/act-taps-[^/]*\.test\.mjs$/, 'a double-outline sweep test'], [/^web\/src\/lib\/layout\/defaults\.ts$/, 'the default layout the sweep walks']];
/** The lines a `git diff -U0` adds or takes out that hold a `use:act`. */
export const actLines = (diff) => diff.split('\n').filter((l) => /^[+-][^+-].*use:act/.test(l));
/**
 * A test that reads `src/` or the build as data: a `readFile`/`readdir`, sync
 * or not, naming one of them on its line. A test that reads the tree any other
 * way must say so here, or the map takes it for one that ran nothing there.
 */
export const READS_TREE = /\bread(?:File|dir)(?:Sync)?\([^\n]*\b(?:src|build|built|web)\b/;
/**
 * The tests that read `tests/` itself as data, the rules over every test file:
 * wait-caps (§16's caps) and testmap-pure (UPGRADE_TESTS, SYNC_TESTS, CHAIN_TESTS and
 * `always` held to the files). No coverage sees a test file read as text, so a
 * test or support module added, edited or deleted runs them beside itself
 * (da-04897: #1668 and #1671 added a bare cap that only staging's wait-caps
 * caught). `testmap-pure.test.mjs` holds any test listing its own directory to
 * this list.
 */
export const READS_TESTS = ['tests/testmap-pure.test.mjs', 'tests/wait-caps.test.mjs'];
/**
 * The tests that read every source file under `web/src/`, and which they read: no browser, no build, seconds
 * (da_r2vvn0r1: mq-check passed a `.svelte` that only CI's initorder caught). calls-pure reads them all too, but runs
 * the CLI's wasm, so it is left to the selection. `testmap-pure.test.mjs` holds any test listing `src/` to this.
 */
export const READS_SRC = {
	'tests/act-guard.test.mjs': /^web\/src\/(?!.*wasm).*\.(svelte|ts|css)$/,
	'tests/initorder.test.mjs': /^web\/src\/.*\.svelte$/,
	'tests/pointer-lift.test.mjs': /^web\/src\/.*\.(svelte|ts)$/,
	'tests/testmap-pure.test.mjs': /^web\/src\/.*\.(svelte|ts|js|mjs)$/
};
/** The rules of READS_TESTS and READS_SRC that read one of `changed`, repo-relative; mq-check.sh runs them first. */
export const rulesOver = (changed) => [
	...new Set(
		changed.flatMap((p) => [
			...(/^web\/tests\/.+\.mjs$/.test(p) ? READS_TESTS : []),
			...Object.keys(READS_SRC).filter((t) => READS_SRC[t].test(p))
		])
	)
].sort();

/**
 * Which test files a change runs: `{full: [reason, …]}`, or `{picked: Map(test
 * → the change that picked it), notes}` (and by the narrow rule `unnamed`, the changed files it has no reader for), each with `sweep`, the sweep's files
 * when `acts` (`actLines` of the diff under web/src) holds any or a SWEPT file changed, and `sweepWhy`, why. `changed` is
 * repo-relative, `tests` every test file this tree has (`tests/x.test.mjs`),
 * `behind` how far the map's commit is behind the base, or null when it is no
 * ancestor.
 */
export function choose({ map, behind, changed, tests, narrow, readers, importers = new Map(), acts = [] }) {
	const sweepWhy = [
		...(acts.length ? ['a use:act line changed'] : []),
		...changed.flatMap((p) => SWEPT.filter(([re]) => re.test(p)).map(([, what]) => `${p}: ${what}`))
	];
	const sweep = sweepWhy.length ? tests.filter((t) => SWEEP.test(t)) : [];
	const onlyReaching = changed.some((p) => REACHES.some(([re]) => re.test(p))) && changed.every((p) => CRATE.test(p) || NOT_WEB.test(p));
	const byMap = !readers && !onlyReaching;
	if (byMap && !map) return { full: ['no web test map'], sweep, sweepWhy };
	const full = [];
	if (byMap && behind === null) full.push(`the map's commit ${map.commit} is not an ancestor of the base`);
	else if (byMap && behind > MAX_BEHIND) full.push(`the map is ${behind} commits behind the base (more than ${MAX_BEHIND})`);
	if (!changed.length) full.push('no file differs from the base');
	const picked = new Map();
	// The narrow rule's own picks say how far each is from the change, and the nearest wins: 0 itself, 1 a direct
	// reader, 2 a reader of an importer. A list's or a rule's say neither, and give way to one that does.
	const hopsOf = new Map();
	const pick = (test, why, hops) => {
		if (!tests.includes(test) || (picked.has(test) && (hops === undefined || hops >= (hopsOf.get(test) ?? Infinity)))) return;
		if (hops !== undefined) hopsOf.set(test, hops);
		picked.set(test, readers && hops !== undefined ? `${why} (${hops} hop${hops === 1 ? '' : 's'})` : why);
	};
	const notes = [];
	const unnamed = [];
	for (const t of sweep) pick(t, `${sweepWhy[0]}: the double-outline sweep (da-isvl4)`);
	for (const path of changed) {
		const p = path.slice('web/'.length);
		for (const [re, these, what] of REACHES) if (re.test(path)) for (const t of these) pick(t, `${path}: ${what}`);
		for (const t of rulesOver([path])) pick(t, `${path}: a rule over every ${path.startsWith('web/src/') ? 'source' : 'test'} file reads it`);
		if (/^web\/tests\/.+\.test\.mjs$/.test(path)) {
			if (tests.includes(p)) pick(p, `${path}: added or edited`, 0);
			else notes.push(`${path}: deleted`);
		} else if (readers && /^web\/(src|tests\/support)\//.test(path)) {
			const by = readers.get(p) ?? [];
			const far = (importers.get(p) ?? []).flatMap((x) => (readers.get(x) ?? []).map((t) => [t, x]));
			if (!by.length && !far.length) {
				const reach = map ? `the coverage map has ${Object.values(map.files).filter((s) => s.includes(p)).length} reaching it` : 'there is no coverage map to ask';
				unnamed.push(`${path}: no test names it or a file importing it; ${reach}`);
				notes.push(`${unnamed.at(-1)}; staging's full run tests it`);
			}
			for (const t of by) pick(t, `${path}: names it`, 1);
			for (const [t, x] of far) pick(t, `${path}: names ${x}, which imports it`, 2);
		} else if (/^web\/(src|tests\/support)\//.test(path)) {
			const by = Object.keys(map.files).filter((t) => map.files[t].includes(p));
			if (!by.length) full.push(`${path}: no test's coverage reaches it (new, unreached, or a worker's)`);
			for (const t of narrow ? narrow(p, by) : by) pick(t, path);
		} else if (path.startsWith('web/')) full.push(`${path}: the web suite reads it (fixtures, config, static, scripts)`);
		else if (CRATE.test(path)) notes.push(`${path}: a crate; staging's full web run tests it`);
		else if (NOT_WEB.test(path)) notes.push(`${path}: no web test reads it`);
		else full.push(`${path}: can reach the web (the CLI's build, a fixture, a kit, CI)`);
	}
	if (full.length) return { full, sweep, sweepWhy };
	if (onlyReaching) return { picked, notes, sweep, sweepWhy };
	if (readers) {
		for (const t of readers.get(READS_TREE.source) ?? []) pick(t, 'reads src/ or the build as data');
		return { picked, notes, unnamed, sweep, sweepWhy };
	}
	for (const t of map.always) pick(t, 'reads src/ or the build as data');
	for (const t of tests) if (!(t in map.files)) pick(t, 'not in the map');
	return { picked, notes, sweep, sweepWhy };
}

/**
 * A path a test names, as `web/`-relative: an import of `src/` (`../src/…`, `#lib/…`) or
 * `tests/support/` (`./support/…`), or the same path read or loaded by its string. A
 * string built of parts names nothing, nor one with no extension (no test imports so): either
 * leaves its reader to staging's full run.
 */
export function namedBy(text) {
	const out = new Set();
	for (const [, s] of text.matchAll(/['"`]([^'"`\s$]+\.\w+)['"`]/g)) {
		const p = s.replace(/^#lib\//, 'src/lib/').replace(/^(\.\.?\/)+|^\/|^web\//, '');
		if (/^src\//.test(p)) out.add(p);
		else if (/^(tests\/)?support\//.test(p)) out.add(p.replace(/^(tests\/)?/, 'tests/'));
	}
	return out;
}

/**
 * The narrow rule's readers: each path some test names (`namedBy`) → those tests, and
 * READS_TREE's source → the tests that read src/ or the build as data. `read(test)`
 * is a test file's text. testmap-pure names src/ files only as fixtures, so it reads none.
 */
export function readersOf(tests, read) {
	const readers = new Map();
	const add = (p, t) => readers.set(p, [...(readers.get(p) ?? []), t]);
	for (const t of tests) {
		const text = read(t);
		if (t !== 'tests/testmap-pure.test.mjs') for (const p of namedBy(text)) add(p, t);
		if (READS_TREE.test(text)) add(READS_TREE.source, t);
	}
	return readers;
}

/**
 * What a `src/` or `tests/support/` module imports, `web/`-relative, of `files` (a Set): a relative, `#lib/` or
 * `$lib/` specifier, static or `import()`, resolved as Vite does here: `.js` to `.ts`, no extension to `.ts`,
 * `.js`, `.svelte` or an `index`. A package's names nothing.
 */
export function importsOf(text, from, files) {
	const out = new Set();
	const dir = from.split('/').slice(0, -1);
	for (const [, spec] of text.matchAll(/(?:\bfrom|\bimport)\s*\(?\s*['"]([^'"]+)['"]/g)) {
		const s = spec.split('?')[0];
		let parts;
		if (/^[#$]lib\//.test(s)) parts = ['src', 'lib', ...s.slice(5).split('/')];
		else if (s.startsWith('.')) parts = [...dir, ...s.split('/')];
		else continue;
		const path = [];
		for (const x of parts) x === '..' ? path.pop() : x !== '.' && path.push(x);
		const p = path.join('/');
		const found = [p, p.replace(/\.js$/, '.ts'), `${p}.ts`, `${p}.js`, `${p}.svelte`, `${p}/index.ts`, `${p}/index.js`].find((c) => files.has(c));
		if (found) out.add(found);
	}
	return out;
}

/** Each `src/` or `tests/support/` module → the modules importing it (`importsOf`); `read(file)` is its text. */
export function importersOf(files, read) {
	const set = new Set(files);
	const importers = new Map();
	for (const f of files) for (const p of importsOf(read(f), f, set)) importers.set(p, [...(importers.get(p) ?? []), f]);
	return importers;
}

/**
 * A line no rule reads: a comment, a blank. Not an import, which changes what its binding
 * calls (da-wps2i); a `*` line only as a doc comment's, a tab-indented ` *`, since code
 * continued onto a line starting `*` multiplies.
 */
const TRIVIAL = /^\s*(\/\/.*|\/\*((?!\*\/).)*(\*\/\s*)?|<!--((?!-->).)*(-->\s*)?|)$|^\t* \*(\s.*|\/)?$/;
/**
 * A line that only defines: a type, a function, or a binding whose value ends on the line
 * with nothing called in it (da-wps2i): a literal, a rune of one, or an arrow, whose body
 * runs only when it is called.
 */
const DEFINITION =
	/^\s*(export\s+)?(type\s+[\w$]|interface\s+[\w$]|(async\s+)?function[\s*]|(let|const|var)\s+[\w$[{][^=;()]*(=\s*(null|undefined|true|false|-?\d[\w.]*|'[^'\\]*'|"[^"\\]*"|`[^`()\\]*`|\[[^()=;]*\]|\{[^()=;]*\}|\$(state(\.raw)?|derived)(<[^()]*>)?\([^()]*\)|(async\s+)?(\([^()]*\)|[\w$]+)\s*(:[^=;]*)?=>(?!.*,\s*[\w$]+\s*=(?![=>]))[^;]*)(\s+as\s+const)?)?\s*;?\s*$)/;

/**
 * Whether new lines only add definitions at the module's top level, `top` tabs in (a
 * `.svelte` script's is one): nothing runs that another changed line did not name. One
 * inside a function can shadow what the function called (da-wps2i).
 */
export function definitionsOnly(texts, top = 0) {
	const real = texts.filter((t) => !TRIVIAL.test(t));
	if (!real.length) return true;
	const depth = (t) => t.length - t.trimStart().length;
	const least = Math.min(...real.map(depth));
	if (least > top) return false;
	return real.filter((t) => depth(t) === least && !/^\s*[)\]}]/.test(t)).every((t) => DEFINITION.test(t));
}

/** A `-U0` diff of one file: `{a, b, c, d, old, new}` per hunk, `@@ -a,b +c,d @@`. */
export function hunksOf(diff) {
	const lines = diff.split('\n');
	const hunks = [];
	for (let i = 0; i < lines.length; i++) {
		const m = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/.exec(lines[i]);
		if (!m) continue;
		const [a, b, c, d] = [m[1], m[2] ?? 1, m[3], m[4] ?? 1].map(Number);
		const body = [];
		for (let left = b + d; left > 0; i++) {
			if (lines[i + 1]?.startsWith('\\')) continue;
			body.push(lines[i + 1]?.slice(1) ?? '');
			left--;
		}
		hunks.push({ a, b, c, d, old: body.slice(0, b), new: body.slice(b) });
	}
	return hunks;
}

/** The lines of the change's old side that the rule reads: what `TRIVIAL` and `definitionsOnly` leave; `top` is `definitionsOnly`'s. */
export function linesThatCount(hunks, top = 0) {
	const keep = new Set();
	for (const { a, b, old, new: added } of hunks) {
		if ([...old, ...added].every((t) => TRIVIAL.test(t))) continue;
		if (b === 0 && definitionsOnly(added, top)) continue;
		const real = old.flatMap((t, i) => (TRIVIAL.test(t) ? [] : [a + i]));
		for (const l of real.length ? real : [Math.max(a, 1), a + 1]) keep.add(l);
	}
	return [...keep];
}

/** A line of a diff's new side (`lag`, the map's commit to the base) on its old side, the map's: a changed line is its hunk's. */
export function toMapLines(line, lag) {
	let delta = 0;
	for (const { a, b, c, d } of lag) {
		const start = d ? c : c + 1;
		if (line < start) break;
		if (line < start + d) {
			const first = Math.max(a, 1);
			return b ? Array.from({ length: b }, (_, i) => first + i) : [first, a + 1];
		}
		delta = (b ? a + b : a + 1) - (start + d);
	}
	return [line + delta];
}

/**
 * `choose`'s `narrow`, the skip rule: each changed line's innermost function's
 * tests, the file's set `by` for a line outside every function. `changedLines(p)`
 * is a source's changed lines in the map's coordinates. A support module is by
 * file: node loads it alone, its top level counting.
 */
export function narrowing(map, changedLines) {
	const { tests, sets, fns } = map.functions;
	const setOf = (fn) => sets[fn[2]].map((i) => tests[i]);
	const around = (p, line) => {
		const holding = (fns[p] ?? []).filter(([first, last]) => first <= line && line <= last);
		const least = Math.min(...holding.map(([first, last]) => last - first));
		return holding.length ? holding.filter(([first, last]) => last - first === least).flatMap(setOf) : null;
	};
	return (p, by) => {
		if (p.startsWith('tests/support/')) return by;
		const out = new Set();
		for (const line of changedLines(p)) for (const t of around(p, line) ?? by) out.add(t);
		return out;
	};
}

/** How many of the map's top readers a PR's narrow selection adds (da_qyjyh468). */
export const MAP_READERS = 15;

/**
 * The test files, of `tests` and not in `picked`, that the map says ran the most of the functions `changed` touches, each
 * with why, MAP_READERS at most, ties by name: a test reaching the code through the page, by tapping and reading the
 * screen, names no source file. `changedLines` is `narrowing`'s, already in the map's coordinates.
 */
export function mapReaders(map, changed, changedLines, tests, picked) {
	const { tests: names, sets, fns } = map.functions;
	const touched = changed
		.map((path) => path.replace(/^web\//, ''))
		.filter((p) => fns[p])
		.flatMap((p) => {
			const lines = changedLines(p);
			return fns[p].filter(([first, last]) => lines.some((l) => first <= l && l <= last));
		});
	const ran = new Map();
	for (const [, , set] of touched) for (const i of sets[set]) ran.set(names[i], (ran.get(names[i]) ?? 0) + 1);
	return [...ran]
		.filter(([t]) => tests.includes(t) && !picked.has(t))
		.sort(([a, n], [b, m]) => m - n || (a < b ? -1 : 1))
		.slice(0, MAP_READERS)
		.map(([t, n]) => [t, `the map: ran ${n} of ${touched.length} changed functions`]);
}

const B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';

/** A source map's `mappings`, per generated line: `[column, source index, source line from 0]` in column order. */
export function decodeMappings(mappings) {
	let source = 0;
	let original = 0;
	return mappings.split(';').map((line) => {
		let column = 0;
		const segments = [];
		for (const segment of line.split(',').filter(Boolean)) {
			const v = [];
			let value = 0;
			let shift = 0;
			for (const ch of segment) {
				const d = B64.indexOf(ch);
				value += (d & 31) << shift;
				if (d & 32) shift += 5;
				else {
					v.push(value & 1 ? -(value >>> 1) : value >>> 1);
					value = shift = 0;
				}
			}
			column += v[0];
			if (v.length > 1) segments.push([column, (source += v[1]), (original += v[2])]);
		}
		return segments;
	});
}

/**
 * The source of the byte at `offset` in a script: `lines` its decoded
 * mappings, `starts` the offset each of its lines starts at. The segment at
 * or before it on its line, else the line's first.
 */
export function sourceAt(lines, starts, offset) {
	let lo = 0;
	let hi = starts.length - 1;
	while (lo < hi) {
		const mid = (lo + hi + 1) >> 1;
		if (starts[mid] <= offset) lo = mid;
		else hi = mid - 1;
	}
	const column = offset - starts[lo];
	const segments = lines[lo] ?? [];
	return (segments.findLast(([c]) => c <= column) ?? segments[0])?.[1];
}

/**
 * The first and last source line, from 1, of the bytes `start` to `end` that
 * came from `source`; null for none. `flat` is a script's `[offset, source,
 * line from 0]` in offset order.
 */
export function linesOf(flat, start, end, source) {
	let lo = 0;
	let hi = flat.length;
	while (lo < hi) {
		const mid = (lo + hi) >> 1;
		if (flat[mid][0] <= start) lo = mid + 1;
		else hi = mid;
	}
	let first = Infinity;
	let last = -1;
	for (let i = Math.max(lo - 1, 0); i < flat.length && flat[i][0] < end; i++) {
		if (flat[i][1] !== source) continue;
		first = Math.min(first, flat[i][2]);
		last = Math.max(last, flat[i][2]);
	}
	return last < 0 ? null : [first + 1, last + 1];
}

/**
 * `{tests, sets, fns: {source: [[first line, last line, index into sets]]}}`
 * from `{source, first, last, tests: Set}`s: 4890 functions share 998 sets of
 * tests, measured in #1458.
 */
export function functionsOf(ran) {
	const tests = [...new Set(ran.flatMap((f) => [...f.tests]))].sort();
	const ids = new Map(tests.map((t, i) => [t, i]));
	const sets = [];
	const seen = new Map();
	const by = new Map();
	for (const f of ran) {
		const key = `${f.source}:${f.first}:${f.last}`;
		by.set(key, by.get(key) ?? { ...f, tests: new Set() });
		for (const t of f.tests) by.get(key).tests.add(t);
	}
	const fns = {};
	for (const f of [...by.values()].sort((a, b) => a.first - b.first || a.last - b.last)) {
		const set = [...f.tests].map((t) => ids.get(t)).sort((a, b) => a - b);
		const key = set.join();
		if (!seen.has(key)) seen.set(key, sets.push(set) - 1);
		(fns[f.source] ??= []).push([f.first, f.last, seen.get(key)]);
	}
	return { tests, sets, fns };
}

/**
 * A source map's path for one of `web/src/`, as `src/…`; undefined for anything
 * else. A worker's map names it under `.svelte-kit/output/`, a page's does not.
 */
export const ours = (source) => {
	const p = source.split('?')[0].replace(/^(\.\.\/)+(\.svelte-kit\/output\/)?/, '');
	return p.startsWith('src/') ? p : undefined;
};

/** `Web-Tests:` trailers' values read: whether one says `all`, the test files each other names, and the names that are none of `tests`. */
export function askedBy(values, tests) {
	const unknown = [];
	let all = false;
	const named = values.map((value) => {
		const files = [];
		for (const name of value.split(',').map((n) => n.trim()).filter(Boolean)) {
			const file = `tests/${name.replace(/^(web\/)?tests\//, '').replace(/\.test\.mjs$/, '')}.test.mjs`;
			if (name.toLowerCase() === 'all') all = true;
			else if (tests.includes(file)) files.push(file);
			else unknown.push(name);
		}
		return { value, files };
	});
	return { all, named: named.filter((n) => n.files.length), unknown };
}

const web = fileURLToPath(new URL('..', import.meta.url));
export const git = (...args) => execFileSync('git', args, { cwd: web, encoding: 'utf8', maxBuffer: 1 << 28 });

/** `ranges` read back to source lines, leaving out what a worker shares. */
function placed(ranges, unmapped) {
	const starts = new Map();
	const nodeLines = (source) => {
		if (!starts.has(source)) {
			const text = readFileSync(join(web, source), 'utf8');
			const at = [0];
			for (let i = text.indexOf('\n'); i !== -1; i = text.indexOf('\n', i + 1)) at.push(i + 1);
			starts.set(source, at.map((offset, line) => [offset, 0, line]));
		}
		return starts.get(source);
	};
	const out = [];
	for (const { script, index: i, source: own, range, tests } of ranges.values()) {
		const [start, end] = range.split('-').map(Number);
		const source = own ?? script.sources[i];
		if (!source || unmapped.has(source)) continue;
		const lines = own ? linesOf(nodeLines(own), start, end, 0) : linesOf(script.flat, start, end, i);
		if (lines) out.push({ source, first: lines[0], last: lines[1], tests });
	}
	return out;
}

function index(raw, out) {
	const build = join(web, 'build');
	const scripts = new Map();
	const script = (path) => {
		if (!scripts.has(path)) {
			const file = join(build, path);
			if (!existsSync(`${file}.map`)) return scripts.set(path, null).get(path);
			const text = readFileSync(file, 'utf8');
			const map = JSON.parse(readFileSync(`${file}.map`, 'utf8'));
			const starts = [0];
			for (let i = text.indexOf('\n'); i !== -1; i = text.indexOf('\n', i + 1)) starts.push(i + 1);
			const lines = decodeMappings(map.mappings);
			const flat = lines.flatMap((segments, g) => segments.map(([c, source, line]) => [starts[g] + c, source, line]));
			scripts.set(path, { lines, flat, starts, sources: map.sources.map(ours) });
		}
		return scripts.get(path);
	};
	const workers = join(build, '_app/immutable/workers');
	const unmapped = new Set(
		readdirSync(workers)
			.filter((f) => f.endsWith('.map'))
			.flatMap((f) => JSON.parse(readFileSync(join(workers, f), 'utf8')).sources.map(ours))
			.filter(Boolean)
	);
	const files = {};
	/** `script:start-end` → the source a function came from and the tests that ran it, for `functions`. */
	const ranges = new Map();
	const ranIn = (key, where, test) => {
		if (!ranges.has(key)) ranges.set(key, { ...where, tests: new Set() });
		ranges.get(key).tests.add(test);
	};
	let lost = 0;
	let unplaced = 0;
	for (const f of readdirSync(raw).filter((f) => f.endsWith('.json'))) {
		const { test, node, nodeFns = {}, browser } = JSON.parse(readFileSync(join(raw, f), 'utf8'));
		const set = (files[test] ??= new Set());
		for (const s of node) set.add(s);
		for (const [source, fns] of Object.entries(nodeFns)) for (const r of fns) ranIn(`${source}:${r}`, { source, range: r }, test);
		for (const [path, offsets] of Object.entries(browser)) {
			// A page's inline scripts are src/app.html's, which no set holds.
			if (!path.endsWith('.js')) continue;
			const s = script(path);
			if (!s) {
				lost += offsets.length;
				continue;
			}
			for (const r of offsets) {
				const i = sourceAt(s.lines, s.starts, parseInt(r));
				if (i === undefined) unplaced++;
				else {
					set.add(s.sources[i]);
					ranIn(`${path}:${r}`, { script: s, index: i, range: r }, test);
				}
			}
		}
	}
	for (const set of Object.values(files)) for (const s of [...set]) if (!s || unmapped.has(s)) set.delete(s);
	const always = readdirSync(join(web, 'tests'), { recursive: true, encoding: 'utf8' })
		.filter((f) => f.endsWith('.test.mjs') && READS_TREE.test(readFileSync(join(web, 'tests', f), 'utf8')))
		.map((f) => `tests/${f}`);
	const map = {
		commit: git('rev-parse', 'HEAD').trim(),
		files: Object.fromEntries(Object.entries(files).sort().map(([t, s]) => [t, [...s].sort()])),
		always
	};
	// The skip rule's alone: losing it must not lose the map, which then selects by file.
	try {
		map.functions = functionsOf(placed(ranges, unmapped));
		console.log(`functions, for the skip rule: ${Object.values(map.functions.fns).flat().length} in ${Object.keys(map.functions.fns).length} sources, ${map.functions.sets.length} sets of tests`);
	} catch (e) {
		console.log(`::warning::no functions in the web map, so a PR selects by file: ${e.message}`);
	}
	writeFileSync(out, JSON.stringify(map) + '\n');
	const sources = new Set(Object.values(map.files).flat());
	console.log(`web test map of ${map.commit}: ${Object.keys(files).length} test files, ${sources.size} source files reached`);
	console.log(`left out, a worker's: ${[...unmapped].join(' ')}`);
	console.log(`always run, reading src/ or the build: ${always.join(' ')}`);
	if (lost) console.log(`${lost} functions in scripts with no source map, not mapped`);
	// Vite's preload helper, which it puts unmapped at the head of a chunk.
	if (unplaced) console.log(`${unplaced} functions on a line the source map says nothing of (Vite's preload helper), not mapped`);
}

/** What `choose` reads, from a map's path and the base. */
export function inputs(mapPath, base) {
	const map = existsSync(mapPath) ? JSON.parse(readFileSync(mapPath, 'utf8')) : undefined;
	const ancestor = map && spawnSync('git', ['merge-base', '--is-ancestor', map.commit, base], { cwd: web }).status === 0;
	const behind = ancestor ? Number(git('rev-list', '--count', `${map.commit}..${base}`)) : null;
	const changed = git('diff', '--name-only', '--no-renames', `${base}...HEAD`).split('\n').filter(Boolean);
	// test.mjs's own list: the DEBUG files are not run under CI.
	const skipDebug = process.env.CI && process.env.DATUM_TEST_DEBUG !== '1';
	const tests = readdirSync(join(web, 'tests'), { recursive: true, encoding: 'utf8' })
		.filter((f) => f.endsWith('.test.mjs') && !(skipDebug && /^debug[^/]*\.test\.mjs$/.test(f)))
		.map((f) => `tests/${f}`)
		.sort();
	return { map, behind, changed, tests };
}

/** `narrowing`'s `changedLines`: the PR's lines that count in a source, read back across what moved from the map's commit to the merge base. */
function changedLines(map, base) {
	const mergeBase = git('merge-base', base, 'HEAD').trim();
	const memo = new Map();
	return (p) => {
		if (!memo.has(p)) {
			const path = `:(top)web/${p}`; // git runs in web/, and a pathspec reads from there
			const hunks = hunksOf(git('diff', '-U0', '--no-renames', `${base}...HEAD`, '--', path));
			const lag = hunksOf(git('diff', '-U0', '--no-renames', map.commit, mergeBase, '--', path));
			memo.set(p, linesThatCount(hunks, p.endsWith('.svelte') ? 1 : 0).flatMap((l) => toMapLines(l, lag)));
		}
		return memo.get(p);
	};
}

function select(mapPath, base, out) {
	mkdirSync(out, { recursive: true });
	for (const f of ['FULL', 'web.tests', 'SWEEP', 'UNNAMED']) rmSync(join(out, f), { force: true });
	const { map, behind, changed, tests } = inputs(mapPath, base);
	if (map) console.log(`web test map of ${map.commit}: ${Object.keys(map.files).length} test files`);
	const acts = actLines(git('diff', '-U0', '--no-renames', `${base}...HEAD`, '--', 'src'));
	const values = git('log', '-z', '--format=%h%x01%(trailers:key=Web-Tests,valueonly,unfold)%x01%B', `${base}..HEAD`).split('\0').flatMap((commit) => {
		const [hash, read, message] = commit.split('\x01');
		const line = message?.match(/^Web-Tests:[ \t]*\S.*/im);
		if (line && !read.trim()) console.log(`::warning::${hash}'s line \`${line[0]}\` is ignored: git reads a trailer only in the message's last paragraph, beside Co-Authored-By. Amend the commit.`);
		return (read ?? '').split('\n').filter((v) => v.trim());
	});
	const { all: trailer, named, unknown } = askedBy(values, tests);
	if (unknown.length) {
		console.error(`::error::a Web-Tests: trailer names no web test file: ${unknown.join(', ')}. Amend the commit.`);
		process.exit(UNKNOWN_TEST);
	}
	const all = process.env.DATUM_WEB_TESTS === 'all' || trailer;
	const everything = all && changed.some((p) => p.startsWith('crates/'));
	if (all) console.log(`${everything ? 'every web test file' : 'by the map'}, as asked (${trailer ? 'a Web-Tests: all trailer' : 'DATUM_WEB_TESTS=all'})`);
	else console.log(`the narrow rule (da-6akb0qt1): what this PR adds or edits and the tests naming a changed file or a module importing it, up to two hops, and the ${MAP_READERS} others the map says ran the most of the changed functions; staging's full run tests the rest (a \`Web-Tests: all\` trailer or the web-tests/all label selects by the map, or every file when crates/ changed, a \`Web-Tests: <file>, <file>\` one adds those)`);
	// Only a web change has readers to find: a crate's or a doc's reads no test file.
	const reading = !all && changed.some((p) => p.startsWith('web/'));
	const readers = all ? undefined : reading ? readersOf(tests, (t) => readFileSync(join(web, t), 'utf8')) : new Map();
	const modules = reading ? ['src', 'tests/support'].filter((d) => existsSync(join(web, d))).flatMap((d) => readdirSync(join(web, d), { recursive: true, encoding: 'utf8' }).filter((f) => /\.(ts|js|mjs|svelte)$/.test(f)).map((f) => `${d}/${f}`)) : [];
	const importers = importersOf(modules, (f) => readFileSync(join(web, f), 'utf8'));
	const byFile = choose({ map, behind, changed, tests, acts, readers, importers });
	let chosen = byFile;
	// The narrow rule reads no map and no changed line.
	if (everything) chosen = { ...byFile, full: ['all, and the diff touches crates/: every web test file (the map has no edge from crates/)'] };
	else if (all && map && !map.functions) console.log('by file: the map holds no functions');
	else if (all && map && !byFile.full) {
		try {
			chosen = choose({ map, behind, changed, tests, acts, narrow: narrowing(map, changedLines(map, base)) });
			const skipped = [...byFile.picked].filter(([t]) => !chosen.picked.has(t));
			console.log(`by changed line, the skip rule (da-9msgc): ${skipped.length} files the changed files' sets hold skipped`);
			for (const [t, why] of skipped) console.log(`  ${t} ✗ ${why}: no changed line its functions ran`);
		} catch (e) {
			console.log(`::warning::the skip rule failed, so this selects by file: ${e.message}`);
		}
	}
	const { full, picked, notes, unnamed, sweep, sweepWhy } = chosen;
	if (sweep.length) {
		console.log('THE DOUBLE-OUTLINE SWEEP RUNS, live (da-isvl4):');
		for (const w of sweepWhy) console.log(`  ${w}`);
		for (const l of acts) console.log(`  ${l.trim()}`);
		writeFileSync(join(out, 'SWEEP'), sweep.map((t) => `${t}\n`).join(''));
	}
	if (full) {
		console.log('FULL WEB SUITE:');
		for (const r of full) console.log(`  ${r}`);
		writeFileSync(join(out, 'FULL'), full.join('\n') + '\n');
		return;
	}
	for (const n of notes) console.log(n);
	for (const { value, files } of named) {
		const added = files.filter((t) => !picked.has(t));
		for (const t of added) picked.set(t, 'a Web-Tests: trailer names it');
		console.log(`\`Web-Tests: ${value}\` added: ${added.join(' ') || 'nothing, each was picked already'}`);
	}
	if (reading && map?.functions) {
		try {
			const top = mapReaders(map, changed, changedLines(map, base), tests, picked);
			for (const [t, why] of top) picked.set(t, why);
			// A sweep's file skips itself on a PR unless SWEEP is written: #2978's first reader was act-taps-dialogs, with no use:act changed.
			const live = top.map(([t]) => t).filter((t) => SWEEP.test(t));
			if (live.length) {
				console.log(`the double-outline sweep's files among the map's readers run live: ${live.join(' ')}`);
				writeFileSync(join(out, 'SWEEP'), live.map((t) => `${t}\n`).join(''));
			}
		} catch (e) {
			console.log(`::warning::the map's top readers could not be read, so the narrow rule alone selects: ${e.message}`);
		}
	}
	if (unnamed?.length) writeFileSync(join(out, 'UNNAMED'), unnamed.map((l) => `${l}\n`).join(''));
	const whole = WHOLE_PAGE.filter((t) => picked.has(t));
	if (whole.length) console.log(`whole-page tests (WHOLE_PAGE), run for any web/src change (READS_BUILD for docs/ too): ${whole.join(' ')}`);
	for (const [t, why] of picked) console.log(`  ${t} ← ${why}`);
	console.log(`${picked.size} of ${tests.length} web test files run, ${tests.length - picked.size} skipped`);
	writeFileSync(join(out, 'web.tests'), [...picked.keys()].map((t) => `${t}\n`).join(''));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
	const [cmd, ...args] = process.argv.slice(2);
	if (cmd === 'index' && args.length === 2) index(...args);
	else if (cmd === 'select' && args.length === 3) select(...args);
	else {
		console.error('usage: node scripts/testmap.mjs index RAW_DIR OUT.json\n       node scripts/testmap.mjs select MAP.json BASE OUT_DIR');
		process.exit(2);
	}
}
