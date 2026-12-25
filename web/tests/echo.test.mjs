// The web asks datum for its action echo as data, and places it (da-xfa4).
//
// Two claims, and the second is the one that rots if nobody watches it.
//
// 1. `echoEnv` asks for `--show json` in the env (`DATUM_SHOW=json`) for
//    the commands that have an echo, and only when EVERY side of a
//    multi-side run has one — and the entry records what was typed, not
//    the page's flag (da-vx31e).
// 2. `NO_ECHO` — the commands it leaves alone — says what the CLI does.
//    That list is a DENYLIST because an argv whose first word is not a
//    command (an alias, a field's own `mood happy` too) is a write under
//    another name and must be asked; the cost of a denylist is that a
//    command added to the CLI and not added here would be asked, and a
//    reader that draws JSON would then answer with it instead of its
//    table. So every word in the list is run through
//    the real CLI here and made to prove it belongs, and every verb that
//    does echo is made to prove it still does.
//
// 3. A reader NO_ECHO cannot name — a kit command, which the database
//    installs — is asked again without the flag (`runEchoed`, da-5x6x0).
//
// The commands run through the app's own seam, which is the real CLI
// compiled to wasm: this is datum answering, not a table written down.

import { readFileSync } from 'node:fs';
import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp } from './support/app.mjs';
import { CLI_BESIDE, ONE_PANE } from './support/layout.mjs';
import { unfold } from './support/bar.mjs';
import { echoEnv, parseEcho } from '../src/lib/echo.ts';

before(startApp);
after(stopApp);

// ONE APP for the file (da-6b3dj, sharedApp in support/app.mjs): `solo`
// empties the database between tests, and what is read off the screen is
// the NEWEST document, so the scrollback of the tests before is not in it.
const shared = sharedApp();
// `main` as a draft of ONE CLI widget: nothing here reads the day frame,
// and drawing it costs what a boot did (da-m1m9a).
const onSeam = (fn) => shared.solo(fn, ONE_PANE);

const ASKED = ['DATUM_SHOW=json'];

describe('echoEnv', () => {
	test('a write verb is asked for its echo', () => {
		assert.deepEqual(echoEnv(['occur', 'coffee']), ASKED);
	});

	test('a command not in the CLI — an alias — is asked too', () => {
		// `mood happy` and `vbp correr` are both write commands the
		// CLI resolves in its own pre-pass; the web cannot tell them from a
		// verb and must not treat an unknown word as a reader.
		assert.deepEqual(echoEnv(['mood', 'happy']), ASKED);
		assert.deepEqual(echoEnv(['vbp', 'correr']), ASKED);
	});

	test('a reader is left alone', () => {
		for (const argv of [['tail'], ['dayview'], ['fields', '--json'], ['db', 'backup', '-']]) {
			assert.deepEqual(echoEnv(argv), [], argv.join(' '));
		}
	});

	test('a global flag in front does not hide the command', () => {
		assert.deepEqual(echoEnv(['--db', '_internal', 'tail']), []);
		assert.deepEqual(echoEnv(['--db', '_internal', 'occur', 'x']), ASKED);
	});

	test('a multi-side run is asked only when every side echoes', () => {
		// The env reaches every side, and a reader would answer with JSON.
		assert.deepEqual(echoEnv(['occur', 'a', ',', 'occur', 'b']), ASKED);
		assert.deepEqual(echoEnv(['occur', 'a', ',', 'tail']), []);
	});
});

describe('the record is what was typed (da-vx31e)', () => {
	test('`why` quotes the line, not the page’s --show', async () => {
		await onSeam(async (app) => {
			await app.submit('occur coffee');
			const why = await app.run(['why', '_LAST']);
			assert.match(why.stdout, /raw_input:\s+occur coffee$/m, why.stdout || why.stderr);
			// …and the CLI widget drew its echo as a document, so it WAS asked for.
			const hid = why.stdout.match(/hid: (\w+)/)?.[1] ?? '';
			const drawn = await app.page.locator('.cli .doc[data-hid]').evaluateAll((all) => all.map((d) => d.dataset.hid));
			assert.ok(drawn.some((h) => h && hid.startsWith(h)), `${hid} not among ${drawn}`);
		});
	});

	test('a --show the reader typed wins', async () => {
		await onSeam(async (app) => {
			await app.submit('occur coffee --show minimal');
			assert.match((await app.stdouts()).at(-1) ?? '', /^MOMENT /);
		});
	});
});

describe('parseEcho', () => {
	const doc = {
		action: 'MOMENT',
		hid: '35mtf',
		id: 'coffee:2026-03-16T09:15Z',
		header: 'MOMENT 35mtf coffee:2026-03-16T09:15Z',
		info: '09:15:00+0  coffee',
		data: [],
		data_inline: ''
	};

	test('the document is read off the last line that parses', () => {
		const out = `a warning on stdout\n${JSON.stringify({ docs: [doc] })}\n`;
		assert.deepEqual(parseEcho(out), [doc]);
	});

	test('no document is null, which is the fallback contract', () => {
		for (const out of ['', 'time  field\n 09:15 coffee\n', '{', '{"docs":[]}', '{"docs":[{}]}']) {
			assert.equal(parseEcho(out), null, JSON.stringify(out));
		}
	});
});

/**
 * The echo arrives painted (da-yu9s).
 *
 * `--show json` strips the ANSI, so for a while the CLI widget's own scrollback
 * showed `occur coffee` in grey beside a table still in datum's colours.
 * The document now carries the colours as data, and both surfaces place
 * them. Measured on the screen, and against the CLI's own numbers: the
 * colour asserted is the one the SAME document called `field_color`, not a
 * hex written down here.
 */
describe('the echo is painted in datum’s colours', () => {
	/** Every run of one surface's info line, as the browser drew it. */
	const runs = (page, root) =>
		page.locator(`${root} .doc .info`).last().evaluate((el) =>
			// The runs, inside the parts the line is cut into (da-7xp82).
			[...el.querySelectorAll('span > span')].map((s) => ({
				text: s.textContent,
				color: getComputedStyle(s).color,
				background: getComputedStyle(s).backgroundColor
			}))
		);

	/**
	 * The line the CLI printed as a frame draws it (da-hbpkw): its time, then
	 * its field and state, the spaces between them the terminal's.
	 */
	const drawnAs = (doc) => doc.info_time + doc.info.slice(doc.info_time.length).replace(/^ */, '');

	/** `#rrggbb` as `getComputedStyle` gives it back. */
	const asRgb = (hex) => {
		const n = parseInt(hex.slice(1), 16);
		return `rgb(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255})`;
	};

	/** No background, as `getComputedStyle` gives it back. */
	const NONE = 'rgba(0, 0, 0, 0)';

	/**
	 * A chip is painted as the CLI paints it (da-dpvub): its colour the
	 * background, its `fg` the text, both the run's in the SAME document.
	 */
	const isChip = (drawn, run) => {
		assert.ok(run?.fg, `the CLI painted ${JSON.stringify(run)} on no background`);
		assert.equal(drawn?.text, run.text);
		assert.deepEqual(
			{ background: drawn.background, color: drawn.color },
			{ background: asRgb(run.color), color: asRgb(run.fg) },
			`${JSON.stringify(run.text)} is not a chip in its colours`
		);
	};

	// The CLI beside a static pane, not alone: the CLI alone draws no output
	// section in the bar (da-mwp4m), and this reads both.
	test('the field is in its own colour, in the bar and in the CLI alike', async () => {
		await shared.solo(async (app) => {
			await app.submit('occur coffee');
			const [doc] = parseEcho((await app.run(['get', 'coffee', '--show', 'json'])).stdout);
			assert.ok(doc.field_color, 'the CLI answered no field colour');
			// The bar's echo is in its output, which every load starts closed (da_u6ng35af).
			await unfold(app.page);

			for (const root of ['.prompt-bar .group:first-child', '.cli']) {
				const drawn = await runs(app.page, root);
				assert.equal(
					drawn.map((r) => r.text).join(''),
					drawnAs(doc),
					`${root}: the painted line is not the line the CLI printed`
				);
				assert.equal(
					doc.info_segments.find((s) => s.text === doc.field)?.color,
					doc.field_color,
					'the field is not in its own colour'
				);
				const field = drawn.filter((r) => r.text === doc.field);
				assert.equal(field.length, 1, `${root}: ${JSON.stringify(drawn)}`);
				isChip(field[0], doc.info_segments.find((s) => s.text === doc.field));
				// The line's first run is its clock, which the CLI leaves unpainted.
				assert.equal(doc.info_segments[0].color, null);
				assert.equal(drawn[0].background, NONE, `${root}: the time is painted on a background`);
			}
			assert.deepEqual(app.errors, []);
		}, CLI_BESIDE);
	});

	test('a state is a chip in its own colour, which is not the field’s', async () => {
		await onSeam(async (app) => {
			// The field exists first, so the echo is its own entry alone.
			await app.declare('mood', 'switch');
			await app.submit('switch mood happy');
			// A change from one state to another: the state left is a chip too.
			await app.submit('switch mood sad');
			// The entry's document: `get` answers with the field's declaration
			// (da-c8mh) first.
			const doc = parseEcho((await app.run(['get', 'mood', '--show', 'json'])).stdout).at(-1);
			assert.equal(doc.state, 'sad');
			assert.notEqual(doc.state_color, doc.field_color);

			const drawn = await runs(app.page, '.cli');
			assert.equal(drawn.map((r) => r.text).join(''), drawnAs(doc));
			const state = doc.info_segments.find((s) => s.text.startsWith(doc.state));
			assert.equal(state?.color, doc.state_color, 'the state is not in its own colour');
			const at = drawn.findIndex((r) => r.text === state.text);
			isChip(drawn[at], state);
			// The edge before it, the state left, a chip in happy's colour.
			const edge = doc.info_segments[doc.info_segments.indexOf(state) - 1];
			assert.ok(edge.fg && edge.color !== doc.state_color, JSON.stringify(doc.info_segments));
			isChip(drawn[at - 1], edge);
			assert.deepEqual(app.errors, []);
		});
	});
});

// A setup's document is what the terminal prints for it, the field, its kind
// and its states, and not the spec entry, which is timed at the epoch and
// holds the spec's raw keys (da-a3u8x).
describe('an entry after now is FUTURE (da-85b0d)', () => {
	test('the bar and the CLI label it FUTURE, and one at now its shape', async () => {
		await shared.solo(async (app) => {
			const labels = () =>
				Promise.all(['.prompt-bar .group:first-child', '.cli'].map((root) => app.page.locator(`${root} .doc .action`).last().textContent()));
			// The bar's echo is in its output, which every load starts closed (da_u6ng35af).
			await unfold(app.page);
			await app.submit('moment coffee -t +5');
			assert.deepEqual(await labels(), ['FUTURE', 'FUTURE']);
			await app.submit('moment tea');
			assert.deepEqual(await labels(), ['MOMENT', 'MOMENT']);
			assert.deepEqual(app.errors, []);
		}, CLI_BESIDE);
	});
});

describe('a setup echoes its summary', () => {
	test('the bar and the CLI draw the field and its states, not 1970', async () => {
		await shared.solo(async (app) => {
			await app.submit('setup mood --kind change --states happy,sad');
			// The bar's echo is in its output, which every load starts closed (da_u6ng35af).
			await unfold(app.page);
			for (const root of ['.prompt-bar .group:first-child', '.cli']) {
				const text = await app.page.locator(`${root} .doc`).last().innerText();
				assert.match(text, /mood\s+change\s+tracked/, `${root}: ${text}`);
				assert.match(text, /states\s+happy · sad/, `${root}: ${text}`);
				assert.doesNotMatch(text, /1970|allowed_states/, `${root}: ${text}`);
			}
			assert.deepEqual(app.errors, []);
		}, CLI_BESIDE);
	});
});

/**
 * The argvs `echoEnv` leaves alone, with arguments that make each one a
 * command the CLI will actually try to run.
 *
 * `db`, `setup`, `alias`, `config`, `sync` and `kit` are groups: the flag
 * they refuse is refused at the subcommand, so each is probed as one.
 *
 * `help`, `repl` and the flag-only argvs are here for da-1hdg: they are
 * not in `datum help`'s command table, which is how a sweep over that
 * table left them getting the flag and turned `help` — the first thing a
 * new user types into the bar — into a parse error.
 */
const READERS = [
	['tail'],
	['head'],
	['grep', 'coffee'],
	['now'],
	['nowview'],
	['dayview'],
	['count'],
	['stats'],
	['ids'],
	['fields'],
	['history'],
	['check'],
	['meta'],
	['db', 'backup', '-'],
	['setup'],
	['setup', 'coffee'],
	['setup', 'coffee', '--json'],
	['alias', 'list'],
	['sync'],
	['kit', 'list'],
	['reparse'],
	['help'],
	['help', 'occur'],
	['repl'],
	['--version'],
	['--help']
];

/** Verbs that DO echo a document (da-yc9w's own list). */
const WRITERS = [
	['occur', 'coffee'],
	// da-amc4h: one document a moved row, as a create's.
	['retime', 'coffee', '-t', '+5'],
	['note', 'coffee', 'jot=a note'],
	['add', 'coffee', '--id', 'a-thing'],
	['start', 'work'],
	['stop', 'work'],
	['switch', 'mood', 'happy'],
	['get', 'coffee'],
	// da-te4id: each echoes the row it writes.
	['ignore', 'coffee'],
	['track', 'coffee'],
	// `_LAST`, not `mood`: a field names its entry AND the TRACK document
	// that declared it (da-c8mh), which is two rows, not one.
	['delete', '_LAST'],
	['undo'],
	// da-ez40f: a change to a spec echoes its entry; `setup` and `setup F` read.
	['setup', 'coffee', '--symbol', '▲'],
	// The flag may come first; the field is still the word that is not one.
	['setup', '--delete', 'coffee']
];

describe('the list says what the CLI does', () => {
	test('every reader would gain nothing or break, which is why it is on the list', async () => {
		await onSeam(async (app) => {
			await app.run(['occur', 'coffee']);
			for (const argv of READERS) {
				assert.deepEqual(echoEnv(argv), [], `${argv.join(' ')} is not on the list`);
				const asked = await app.run([...argv, '--show', 'json']);
				const refused = asked.stderr.includes('unexpected flag: --show');
				assert.ok(
					refused || parseEcho(asked.stdout) === null,
					`${argv.join(' ')} echoes documents — it does not belong in NO_ECHO`
				);
			}
		});
	});

	test('every echoing verb still answers with a document', async () => {
		await onSeam(async (app) => {
			for (const argv of WRITERS) {
				const result = await app.run([...argv, '--show', 'json']);
				assert.deepEqual(echoEnv(argv), ASKED, `${argv.join(' ')} is on the list by mistake`);
				assert.ok(
					parseEcho(result.stdout),
					`${argv.join(' ')} → ${result.code} ${result.stdout || result.stderr}`
				);
				// A second on: the clock is held, and `stop work` at the
				// instant `start work` began would close a block of nothing.
				await app.clock.forward(1000);
			}
		});
	});
});

/**
 * A kit command is a reader the list cannot hold (da-5x6x0): its name is
 * the database's. Given `--show json` it prints its rows as JSON (da-7ramf),
 * so the page asks it again without the flag, and the bar shows its table.
 */
describe('a kit command answers with its table', () => {
	const chores = readFileSync(new URL('../../kits/chores.toml', import.meta.url), 'utf8');

	test('chorelist in the bar prints the table, not its JSON', async () => {
		await onSeam(async (app) => {
			const installed = await app.run(['kit', 'install', '--yes', '-'], chores);
			assert.equal(installed.code, 0, installed.stderr);
			await app.run(['occur', 'laundry', '-d', '-3', 'next_date=+1']);
			// Control: the flag the page appends does get the rows as JSON.
			const asked = await app.run(['chorelist', '--show', 'json']);
			assert.match(asked.stdout, /^\[\{.*"field":"laundry"/, asked.stdout || asked.stderr);

			await app.submit('chorelist');
			const shown = (await app.stdouts()).at(-1);
			assert.match(shown, /Field\s+ITI\s+Due/, shown);
			assert.match(shown, /laundry/, shown);
			assert.doesNotMatch(shown, /^\[/, shown);

			// Again: the page has learned the word, and it is still the table.
			await app.submit('chorelist');
			assert.match((await app.stdouts()).at(-1), /Field\s+ITI\s+Due/);
			// Both keep their columns (da_lldual1t).
			const spaces = await app.page.locator('.cli pre').evaluateAll((els) => els.map((el) => getComputedStyle(el).whiteSpace));
			assert.deepEqual(spaces.slice(-2), ['pre', 'pre']);
		});
	});
});

/**
 * A kit's alias logs in the bar as it does in the CLI (da-tckse). Typed
 * into the bar, so the argv is the one the page sends: the alias's name
 * and its words, with `DATUM_SHOW=json` (da-vx31e; until then a `--show
 * json` appended to argv). Two ways that broke:
 * the alias walk took `json` for a positional, so `feel 3` stored
 * `feel=3` under `--show`; and an alias expanding to `track` (the chores
 * kit's `newchore` until da-npjfk) refused the flag, which it takes since
 * da-te4id. `newchore` is `setup … --verb moment` now (da-npjfk).
 */
describe('a kit alias logs in the bar', () => {
	const chores = readFileSync(new URL('../../kits/chores.toml', import.meta.url), 'utf8');

	test('feel, spent and newchore log, and the slots get their words', async () => {
		await onSeam(async (app) => {
			const installed = await app.run(['kit', 'install', '--yes', '-'], chores);
			assert.equal(installed.code, 0, installed.stderr);
			await app.run(['alias', 'set', 'feel', 'occur mood -k feel -k energy= -C']);
			await app.run(['alias', 'set', 'spent', 'occur spent -k amount -k category -C']);

			const last = async (field) =>
				parseEcho((await app.run(['get', field, '--show', 'json'])).stdout)?.at(-1);

			await app.submit('feel 3');
			assert.equal((await last('mood'))?.data_inline, 'feel: 3');

			await app.submit('spent 12.50 food');
			assert.equal((await last('spent'))?.data_inline, 'amount: 12.5, category: "food"');

			const tracked = async () =>
				(await app.run(['grep', '-f', 'vacuum', 'TRACKED'])).stdout.match(/TRACKED/g)?.length ?? 0;
			await app.submit('newchore vacuum 4');
			// `setup F …` echoes the spec it wrote and logs nothing (da-npjfk).
			const answered = async () =>
				parseEcho(await app.page.evaluate(() => window.datum.bar.last().result.stdout))?.map((d) => d.action);
			assert.deepEqual(await answered(), ['MOMENT']);
			assert.equal(await tracked(), 0);
			const spec = await app.run(['setup', 'vacuum', '--json']);
			assert.match(spec.stdout, /next_date=\+4/, spec.stdout || spec.stderr);

			// Again, now the page has learned the word: it runs, and writes
			// nothing, the spec being the same (da-6fvys).
			await app.clock.forward(1000);
			await app.submit('newchore vacuum 4');
			assert.deepEqual(await answered(), ['NODIFF']);
			assert.equal(await tracked(), 0);
		});
	});
});
