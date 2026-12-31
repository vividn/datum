# The gate, CI's selections and dependencies

What runs for a change, here and on its PR. Its rules hold as `AGENTS.md`'s do. Change it in the same commit as the behavior it describes.

## Pre-submit

Before opening a PR, run the gate:

```bash
bash scripts/mq-check.sh
```

A can's gate runs six web files at nice 10, whatever the caller pinned, and adds a
line to `$TMPDIR/datum-gates.log`. So run the gate, `--full` if you need the whole
suite, rather than `pnpm test` with `DATUM_TEST_CONCURRENCY` pinned, which that log
never sees.
Its last line, on a red run too, says what ran and what did not, «NOT run here: …, left to CI»: take your closing words from it (da_7zppy4gm).
When the diff touches a crate in `datum-cli.wasm` and not every web file ran, it adds that `cd web && pnpm test` runs them all (da_miianu67).
When a half had no selection (a manifest, a migration, too many web files), it ends by saying that only the PR's own tests ran, and why (da_zf647c6o).
`node web/scripts/test.mjs` runs against the build already in `web/build`; `pnpm test` (and the gate) builds first, so
after a `web/src/` edit run one of those, or `DATUM_TEST_LEVERS=1 pnpm run build`, before `test.mjs`, which refuses a
build made without the levers (da_1tt0reyh).
The preview the tests open serves `web/.svelte-kit/output`, not `web/build`: a build swapped or edited by hand in `web/build` tests nothing (da_h71t52ut).
Run one web run at a time in a worktree: the gate and a `pnpm test` beside it both build into
`web/.svelte-kit/output`, and each fails the other's build.

It runs what CI would run for this PR, by the same selections (da-678rb), and
prints which tests and why, so a PR description can say so. For Rust: `cargo
xtask check lint`, then `scripts/check-changed.sh --no-tests` (`cargo fmt
--check`, then clippy, build and doc tests scoped to the crates you touched plus
their workspace dependents, on a workspace-root config change or when the
closure is most of the workspace the whole of them), then the tests `cargo xtask
testmap select` picks. Those need the pinned cargo-nextest: where it is missing or another
version, the gate installs it (`scripts/install-nextest.sh`), and where it can't and there is none, runs the
closure's whole crates with `cargo test`. For `web/`: `pnpm run check`, then the files `node
web/scripts/testmap.mjs select` picks, through `DATUM_TEST_ONLY`. A PR into an
integration branch (its fork point is on one the permit lists) runs that entry's
`web_tests`, as `CI (integration)` does, with the PR's own edited test files. For
docs alone, nothing.

Where the selection says the whole suite (a stale map, a shared file, CI itself),
or picks more web files than `MAX_LOCAL_WEB_FILES` in the script, a can runs the
PR's own new and edited tests, prints the reason, and passes: CI runs the rest
and is the verdict, and the box is shared. Whatever the selection, a change under
`web/tests/` or `web/src/` first runs the rules over every test or source file that
read it (`READS_TESTS` and `READS_SRC` in `web/scripts/testmap.mjs`: `wait-caps`,
`initorder` and their kind), with plain `node --test`, no build, in seconds (da-riuti,
da_r2vvn0r1). `--full` (or `MQ_FULL=1`) runs the
closure's whole crates and, whatever the diff, the whole web suite, as the refinery's verdict always
does (`*/alchemiter`); `DATUM_WEB_TESTS=all` on a diff touching `crates/` runs the whole web suite
and leaves the Rust tests the selection's (da_0chgsysg); `--dry-run` prints what would run and runs no check. Do not
run `cargo test --workspace` or `scripts/check.sh` for a localized change. CI on a PR runs the Rust tests
its change can reach by per-test coverage (`cargo xtask testmap select`
against the `testmap` branch's map of a staging commit, da-fnt3v) — for
`README.md`, `AGENTS.md`, a `docs/**/*.md` or `web/static/agents.md`, the tests that read the docs (`DOC_READERS`,
da-1nqv4), which docs alone run nowhere else, and for a file the release key is quoted in the test
that reads it (`RELEASE_KEY_QUOTES`, da-mc8b1) — and
everything when the change is a manifest, a build script, CI, a non-Rust
file under `crates/` or the map is missing or stale; the job log names each
test or the reason. Staging runs the full workspace, and that is the safety
net for what a scoped run cannot reach.

CI's compile cache (sccache), cargo registry and pnpm store are read-only to every job, push or PR: a
writer outside the runners fills them from staging and main tips, and no job ever holds a key that
writes (`scripts/ci-cache.sh`, da_3ix3uldz). A cargo step added to ci.yml hits only what that script's
`build` compiles too.

A PR's web tests are the NARROW rule's (da-6akb0qt1; vividn, 2026-12-10: «staging can catch the full run a lot more
gracefully»): the test files it adds or edits (0 hops), those naming a changed `web/src/` or `tests/support/` file
by an import or a path (1 hop) or naming a module that imports it (2 hops; vividn, 2026-12-10, two of twelve
staging reds were two hops out), those reading src/ or the build as data, the whole-page tests for any `web/src/`
change, and those reading the whole build for a `docs/` one too (`WHOLE_PAGE`: every word a page draws, every
file a build emits, which no import shows, da_0m700k3c), and the lists and rules above; three
hops or more is staging's. Beside them run the 15 test files the map says ran the most of the functions the diff
changes (`MAP_READERS`, da_qyjyh468), as a test that taps and reads the page names no source file; with no map on the
`testmap` branch, or a line outside every function (a `<style>`), none.
A double-outline sweep file (`act-taps-*`) among them runs live. A changed file with no reader at either is named in the PR's fail-before comment with the map's
count of the tests reaching it, for a reviewer to ask for them (da_g6wye27f). `select` prints each file's hops. A `Web-Tests: all` commit trailer, or the
`web-tests/all` label, selects by the map instead, below, or every web test file when the diff touches `crates/` too,
to which the map has no edge (da_0chgsysg, da_odo711qe). Adding the label runs the PR's current head again, with no
push, once the run in progress ends, and any other label runs nothing (da_0lu14yf9).
A trailer naming test files (`Web-Tests: daystrip, nowpoint`, or `web/tests/daystrip.test.mjs`) adds them to the
selection, every commit's adding up. A name no test file has fails `mq-check.sh` and CI's gate,
naming it (da_dynmxg7z).
The trailer is git's only in the message's last paragraph, beside `Co-Authored-By`: a line above a blank line is body
text, and the narrow rule runs (#2582), with a warning in the gate's log naming the commit (da_ivre1sdv).
By the map, a `web/src/` file selects by its changed lines (the skip rule, da-9msgc, measured in shadow by da-17v3h on the
`testmap-shadow` branch): a line selects the tests that ran the innermost function around it, the file's whole set
outside every function, and nothing for a comment or an insert of definitions alone at a module's top level (da-wps2i). `select` names each
file it skipped; staging's full web run catches what it misses.

A PR's CI runs no web suite for a change under `crates/` (da-q587o): one that
changes only `crates/`, docs and markdown runs none and only checks that the
CLI still compiles for datum.day (`node web/scripts/build-cli-wasm.mjs
--check`) unless it asks for «all» by the label or the trailer (da_odo711qe),
and one that also changes `web/` runs the web tests its `web/` change
selects. A change under `crates/datum-core/src/migrations/` also runs
the web tests that upgrade a file (`UPGRADE_TESTS` in `web/scripts/testmap.mjs`,
da-ako1r), as a schema bump reaches every browser's next open, and one to
datum.day's sync store (`crates/datum-sync-wire/src/`, core's `db/sync*`, the
`sync` commands) the web tests that start a relay (`SYNC_TESTS`, a list a
test holds to every file calling `startRelay(`, da-33tn8) and those that run a
chain command without one (`CHAIN_TESTS`, held to every file `CHAINS` matches:
`sync chain`, a seeded `_chain.sql`, a support helper running one; da_mctc0zn5). Staging's full
run is what tests any other crate change against datum.day. So a change under `crates/` that alters what a command prints or
accepts — its `--json` shape, its text, a flag, an error — looks for that
command's callers in `web/src` (`git grep -n '<command>' web/src`), runs the
web test files that reach them (`DATUM_TEST_ONLY=<a file listing
tests/<file>.test.mjs, one a line> pnpm test`), and changes the web too where
it reads the old shape.

## Dependencies

A new or changed dependency waits for vividn (da-jks33; vividn, 2026-10-31: «Adding a dependency should be a
carefully deliberated event»). `.forgejo/workflows/dependencies.yml` runs `scripts/lockfile-check.py` over
`Cargo.lock` and `web/pnpm-lock.yaml` against the PR's merge base. Any third-party package added, or changed in
version, source or checksum, puts `review/steward` on the PR and names them in a comment, and the merge gate then
waits for his APPROVED at the head. Where every one is a patch bump from the same registry that a published advisory
names affected at the old version and patched at the new (RustSec's advisory-db, the npm registry's advisories), the
label is `review/hero` instead, the comment naming each advisory; any failure fetching or reading them holds for him
(da-ftorw; vividn, 2026-11-19: «Yes advisory-driven patch bumps can skip my click»). A patch bump no advisory names
rides with one that does when that one's new lock entry depends on it, as url 2.5.9 requires form_urlencoded 1.2.3
(da-qv5so, vividn, 2026-11-30), and a PR held out of the lane says which line in its job's log. A removal asks nothing. A `git` source in `Cargo.lock` is red, approved or not.
Holding a PR through that label is the gate's, not the forge's: a merge that does not go through `ct pr merge` is
held only by staging's own rule. A label left after the dependency has gone from the PR is taken off by hand.
`review/steward` is not exclusive on the forge, so it and `review/hero` stand together; the job fails if that
setting is lost (da-6125t).

`minimumReleaseAge` in `web/pnpm-workspace.yaml` is a week. pnpm 11.4 refuses a version younger than that on `add`,
picks the newest old enough for a range, and fails any install, `--frozen-lockfile` too, on a lockfile that names
one. An urgent fix goes in `minimumReleaseAgeExclude`, which vividn approves as that file is his. The pinned cargo
(1.97.1) has no such delay, nor has stable (1.99.1): `registry.global-min-publish-age` arrives in Rust 1.100
(da-6wsr6). CI's cargo builds run `--locked`; `scripts/mq-check.sh` and `check.sh` are local and do not.
