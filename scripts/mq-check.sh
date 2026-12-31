#!/usr/bin/env bash
# The merge queue's check, path-gated.
#
# Until 2026-09-15 the queue ran `cargo build --all-targets`, `cargo test
# --workspace` and clippy on this box for EVERY landing, web-only ones
# included — twelve full workspace builds on 09-15 alone, each beside the
# cans' own `scripts/check.sh` run of the same battery — and never ran the
# web suite, so a web failure reached main (19841c4) and was caught by CI
# only after the merge. vividn, 18:15: "make those improvements".
#
# So: the Rust battery runs when Rust changed; the web suite runs when web/
# changed; a docs-only landing runs nothing.
#
# And the Rust battery is scoped to the crates the diff touches plus their
# workspace dependents (`scripts/check-changed.sh`, which falls back to the
# full `scripts/check.sh` on a root-config change or a closure of >=75% of
# the crates). This is the gate every can runs before `ct done`, and the
# full battery made a one-crate change pay ~25 minutes of workspace build
# for 4 seconds of signal (da-kf28). The full workspace still runs on
# staging, whose green commit main is promoted to (`.forgejo/workflows/ci.yml`).
#
# And a can's tests are what CI runs for its PR, read from the same selections
# (da-678rb, vividn, 2026-10-30: «run the smaller subset that ci runs rather than
# everything for PRs in general … full runs should be saved for staging»): the
# test map's picks, the permit's `web_tests` on an integration branch. Where a
# selection says the whole suite, or picks more web files than
# MAX_LOCAL_WEB_FILES, a can runs the PR's own new and edited tests, says why,
# and passes: CI is the verdict and the box is shared. `--full` (or MQ_FULL=1)
# is the whole web suite, whatever the diff, and the closure's whole crates, which
# the refinery's verdict always runs. DATUM_WEB_TESTS=all on a diff touching crates/
# is the whole web suite alone. `--dry-run` prints what would run and runs no check.
#
# The queue's environment may not have node on PATH (it is nvm's, loaded by
# an interactive shell's rc file), so the web half puts it there itself.
set -euo pipefail

cd "$(dirname "$0")/.."

# Above this many web files a selection is treated as the whole suite. It sits
# above every narrow-rule selection seen, 25 to 70 of 348 files over 15 PRs, and
# the 15 the test map adds to one (MAP_READERS in web/scripts/testmap.mjs)
# (vividn, 2026-12-22: the local gate runs what CI runs): at 20 every one was over
# it, and a can met in CI the reds its own gate had skipped (#2754).
MAX_LOCAL_WEB_FILES=95

full="${MQ_FULL:-}"
dry=
for arg in "$@"; do
  case "$arg" in
    --full) full=1 ;;
    --dry-run) dry=1 ;;
    *) echo "usage: mq-check.sh [--full] [--dry-run]" >&2; exit 2 ;;
  esac
done

# The last line of every run, a red or killed one too: what ran and what did not
# (da_7zppy4gm), since a can takes its closing words from the last thing it reads.
# Each half is what ran itself recorded: the web files as they completed, nextest's
# own counts, the crates whose whole tests check-changed.sh came to. `web_red` and
# `rust_red` are set while a half's tests run, so an exit there leaves them set.
sel="$(mktemp -d)"
web_red= rust_red= rust_asked=
summary() {
  local all ran crates n rust rest verb=ran reads= broad= half
  all="$(cd web && find tests -name '*.test.mjs' | sort)"
  ran="$(sort -u "$sel/web.ran" 2>/dev/null | comm -12 - <(echo "$all") | grep -c . || true)"
  all="$(grep -c . <<<"$all" || true)"
  crates="$(git ls-files '*/Cargo.toml' | wc -l)"
  if [ -e "$sel/crates.ran" ]; then
    n="$(cat "$sel/crates.ran")"
    [ "$n" != all ] || n=$crates
    rust="$n crates' Rust tests" rest="the e2e-full cohort"
    [ "$n" = "$crates" ] || rest="$((crates - n)) crates and $rest"
  elif [ -n "$dry" ] && [ -n "$rust_asked" ]; then
    rust="the closure's crates' Rust tests" rest="the crates outside it and the e2e-full cohort"
  else
    n="$(sed 's/\x1b\[[0-9;]*m//g' "$sel/nextest.log" 2>/dev/null | awk '$1 == "Summary" && match($0, /[0-9]+(\/[0-9]+)? tests? run/) { n += substr($0, RSTART) } END { print n + 0 }')"
    rust="$n Rust tests" rest="the other Rust tests of $crates crates"
    [ "$n" != 0 ] || rest="$crates crates"
  fi
  # The crates are those in datum-cli.wasm, whose commands the web tests run (da_miianu67).
  if [ -z "$full" ] && [ "$ran" != "$all" ] &&
    grep -qP '^crates/datum-(cli|commands|core|layout|parse|sync|sync-wire)/(?!tests/)' <<<"${changed:-}"; then
    reads="; a changed command is read by web tests the selection doesn't reach: \`cd web && pnpm test\` runs them all"
  fi
  # Too broad for a selection, its count is of the PR's own tests, and reads like a small change's (da_zf647c6o).
  for half in rust web; do
    [ ! -s "$sel/$half/FULL" ] ||
      broad+="${broad:+, }$half ($(awk 'NR == 1 { r = $0 } END { print r (NR > 1 ? "; and " NR - 1 " more" : "") }' "$sel/$half/FULL"))"
  done
  [ -z "$broad" ] || broad="; NOT a small change's selection: only the PR's own tests run here, for $broad; CI runs the rest"
  [ "$ran" = "$all" ] || rest="$((all - ran)) web test files, $rest"
  if [ -n "$dry" ]; then
    verb="would run" ran="$ran web test files"
  else
    ran="$ran web test files$(verdict "$ran" "$web_red")" rust="$rust$(verdict "${n:-0}" "$rust_red")"
  fi
  [ "$1" = 0 ] || verb="FAILED (exit $1); $verb"
  echo "mq-check: $verb $ran, $rust; NOT run here: $rest, left to CI$reads$broad"
}
verdict() { if [ -n "$2" ]; then echo " (NOT passed)"; elif [ "$1" != 0 ]; then echo " (passed)"; fi; }
gate_start=
trap 'code=$?; [ -z "$gate_start" ] || { echo "$(date -Is) $role ran=$((SECONDS - gate_start))s exit=$code load=$(cut -d" " -f1 /proc/loadavg)" >>"${TMPDIR:-/tmp}/datum-gates.log"; } 2>/dev/null || true; summary "$code" || true; rm -rf "$sel"' EXIT
# Left to itself a killed bash runs that trap with the last command's status.
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

# Who runs it decides how hard it may press on the box. The refinery's verdict
# (role `<kiez>/alchemiter`) names its own numbers, so its files are not the
# cans'; its whole web suite still takes a slot below, as any does. A can sharing the box runs the same gate before
# `ct done`. Reading the load left it at one file for hours, so cans pinned six
# and read nothing (da-5f20z, da-9az39), so it runs six files whatever it pinned,
# at nice 10 so the refinery and the sessions go first, and its nextest takes a
# quarter of the cores. Each adds a line to `$TMPDIR/datum-gates.log`, which is
# what says whether real gates still push the load past twice the cores: if they
# do, a queue comes back with that measurement behind it (vremya, 2026-10-30, on
# #1463, whose first head holds one). Anyone else, CI included (which never runs
# this script), keeps the tools' defaults.
role="${CT_ROLE:-${GT_ROLE:-}}"
can=
case "$role" in
  */alchemiter | */refinery) refinery=1; full=1 ;;
  *) refinery= ;;
esac
case "$role" in
  */cans/*) can=1; cores="$(nproc)"; export NEXTEST_TEST_THREADS="${NEXTEST_TEST_THREADS:-$(( cores / 4 > 2 ? cores / 4 : 2 ))}" ;;
esac

# Cans branch from staging, which runs ahead of main: diffing against main
# made a one-line change pay for every crate staging touched (da-0k6rq). So by
# default the base is the NEARER of the two: `git merge-base HEAD A B` is the
# merge base of HEAD and a hypothetical merge of A and B. A branch whose fork
# point is on a listed integration branch and not on staging is that branch's
# PR. The tip of one is its final PR, into staging. `pr_base` is what the PR is
# read against, as CI's `origin/$BASE`.
integration=
if [ -n "${MQ_BASE:-}" ]; then
  bases=("$MQ_BASE")
  pr_base="$MQ_BASE"
  ! python3 scripts/integration-permit.py "${MQ_BASE#origin/}" >/dev/null || integration="${MQ_BASE#origin/}"
else
  # CI reads the tips; a selection read against stale refs answers «stale map».
  git fetch -q --no-tags origin +refs/heads/testmap:refs/remotes/origin/testmap \
    +refs/heads/staging:refs/remotes/origin/staging '+refs/heads/integration/*:refs/remotes/origin/integration/*' 2>/dev/null ||
    echo "mq-check: could not fetch; reading the refs this clone has"
  bases=()
  for ref in origin/staging origin/main; do
    git rev-parse --verify --quiet "$ref" >/dev/null && bases+=("$ref")
  done
  [ "${#bases[@]}" -gt 0 ] || { echo "mq-check: no base ref (origin/staging or origin/main) to read the PR against" >&2; exit 1; }
  pr_base="${bases[0]}"
  if [ "$pr_base" = origin/staging ]; then
    for ref in $(git for-each-ref --format='%(refname:short)' refs/remotes/origin/integration/); do
      fork="$(git merge-base HEAD "$ref" || true)"
      [ -n "$fork" ] && [ "$fork" != "$(git rev-parse HEAD)" ] || continue
      [ "$(git rev-list --count "origin/staging..$fork")" -gt 0 ] || continue
      python3 scripts/integration-permit.py "${ref#origin/}" >/dev/null || continue
      integration="${ref#origin/}" pr_base="$ref" bases=("$ref")
      break
    done
  fi
fi
merge_base="$(git merge-base HEAD "${bases[@]}")"
changed="$(git diff --name-only "$merge_base" HEAD)"

# The cannery hard-pauses a PR whose diff adds a character that hides, and only
# vividn lifts it; those so far were benign, a literal U+200B where `\u200b`
# would do (#2363, da-quxws). So an added line holding one is refused here, with
# the escape to spell it as. The set is the cannery's (cantown
# `cannery/cannery.py`: `invisible_at`, `plain_sgr`, `sgr_place`, `hidden_chars`, and
# `ct ready`'s space of category Zs other than U+0020, cn_fgikno14), never wider,
# and nothing records that this passed: the cannery still reads every diff.
# A control character or such a space in a golden or testdata file is only
# warned of: the cannery pauses it, and vividn dismisses it (da-x1yzj).
git diff --no-color --no-ext-diff -U0 "$merge_base" HEAD | python3 -c '
import re, sys, unicodedata
INVISIBLE = re.compile(r"[\ufe00-\ufe0f\U000e0100-\U000e01ef]{2,}|[\x00-\x08\x0b\x0c"
                       r"\x0e-\x1f\x7f-\x9f\u115f\u1160\u2800\u3164\uffa0\U000e0100-\U000e01ef]")
SGR_PATHS = ("crates/datum-commands/tests/goldens/terminal/", "crates/datum-parity/goldens/text/expected/")
SGR_DIRS = {"testdata", "golden", "goldens", "fixtures"}
SGR_EXTS = (".ansi", ".txt", ".out", ".golden", ".snap")
def sgr_place(path, mode):
    return mode == "100644" and path.endswith(SGR_EXTS) and (
        path.startswith(SGR_PATHS) or not SGR_DIRS.isdisjoint(path.split("/")[:-1]))
def plain_sgr(text):
    ok = set()
    for m in re.finditer(r"\x1b\[([0-9;]*)m", text):
        ps, i = [int(p or 0) for p in m[1].split(";")], 0
        while i < len(ps) and ps[i] != 8:
            ext = ps[i] in (38, 48, 58) and i + 1 < len(ps)
            i += 1 + ({5: 2, 2: 4}.get(ps[i + 1], 0) if ext else 0)
        if i >= len(ps):
            ok.add(m.start())
    return ok
refused, path, mode, n, head = 0, "", "", 0, False
for ln in sys.stdin.buffer.read().decode("utf-8", "replace").split("\n"):
    if ln.startswith("diff --git "):
        path, mode, head = "", "", True
    elif head and (m := re.match(r"(?:new file mode|new mode|index \S+) (\d+)$", ln)):
        mode = m[1]
    elif head and ln.startswith("+++ "):
        path = ln[6:] if ln.startswith("+++ b/") else ln[4:]
    elif m := re.match(r"@@ -\S+ \+(\d+)", ln):
        n, head = int(m[1]), False
    elif ln.startswith("+") and not head:
        text = ln[1:]
        sgr = plain_sgr(text) if sgr_place(path, mode) else set()
        at = {i for i, c in enumerate(text) if c != " " and unicodedata.category(c) in ("Cf", "Zs")} | {i for m in INVISIBLE.finditer(text) for i in range(*m.span())}
        for i in sorted(at - sgr - ({0} if n == 1 and text[:1] == "\ufeff" else set())):
            c = ord(text[i])
            name = "U+%04X %s" % (c, unicodedata.name(text[i], "CONTROL"))
            if unicodedata.category(text[i]) in ("Cc", "Zs") and re.search(r"(^|/)(goldens?|testdata|fixtures?)/", path):
                print(f"mq-check: warning: {path}:{n} holds {name}: the cannery pauses for it, and vividn dismisses it if it must stay", file=sys.stderr)
            else:
                refused = 1
                print(f"mq-check: {path}:{n} adds {name}, which the cannery pauses for: spell it " + (f"\\u{c:04x}" if c <= 0xFFFF else f"\\u{{{c:x}}}") + " (or the language\x27s escape" + (", &nbsp; in Markdown" if c == 0xA0 else "") + ")", file=sys.stderr)
        n += 1
sys.exit(refused)
' || { echo "mq-check: refused: an added line holds a character the cannery pauses for" >&2; exit 1; }

rust="$(printf '%s\n' "$changed" | grep -E '^(crates/|xtask/|Cargo\.(toml|lock)$|rust-toolchain|scripts/check(-changed)?\.sh$)' || true)"
# A migration runs the web tests that upgrade a file, and a change to datum.day's
# sync store those that sync, as CI does (da-ako1r, da-33tn8).
web="$(printf '%s\n' "$changed" | grep -E '^web/|^crates/datum-core/src/migrations/|^crates/datum-sync-wire/src/|^crates/datum-core/src/db/sync|^crates/datum-commands/src/commands/sync' || true)"
# No path says which web tests a crate's change reaches, so --full asks none (da_v1ms9zv0).
# Nor has the web map an edge from crates/, so DATUM_WEB_TESTS=all beside one is the whole suite too (da_0chgsysg).
web_full="$full"
[ "${DATUM_WEB_TESTS:-}" != all ] || ! grep -q '^crates/' <<<"$changed" || web_full=1
[ -z "$web_full" ] || web=all

[ -z "$integration" ] || echo "mq-check: this is a PR into $integration, read against $pr_base"

# What CI's `cargo nextest` steps run, read from `testmap select`'s lists: its
# picks, or on FULL the tests the PR adds or edits, by name.
rust_tests() {
  git show origin/testmap:testmap.json >"$sel/testmap.json" 2>/dev/null || { rm -f "$sel/testmap.json"; echo "mq-check: no testmap branch"; }
  ${MQ_XTASK:-cargo run -q -p xtask --} testmap select "$sel/testmap.json" "$pr_base" "$sel/rust" ||
    { mkdir -p "$sel/rust"; echo "the selection failed" >"$sel/rust/FULL"; }
  local cohort names=() new run
  for cohort in workspace e2e-full; do
    run=(cargo nextest run --workspace --no-fail-fast --no-tests=pass)
    [ "$cohort" = workspace ] || run=(cargo nextest run -p datum-commands --test e2e --features e2e-full --no-fail-fast --no-tests=pass)
    new=()
    [ ! -s "$sel/rust/new.tests" ] || mapfile -t new <"$sel/rust/new.tests"
    if [ -e "$sel/rust/FULL" ]; then
      [ "$cohort" = workspace ] && echo "mq-check: Rust tests: not the whole suite, which CI runs: $(paste -sd';' "$sel/rust/FULL")"
      if [ "${#new[@]}" -eq 0 ]; then echo "mq-check: Rust tests ($cohort): the PR adds or edits none"; continue; fi
      run+=("${new[@]}")
    else
      names=()
      [ ! -s "$sel/rust/$cohort.tests" ] || mapfile -t names <"$sel/rust/$cohort.tests"
      if [ "${#names[@]}" -eq 0 ] && [ "${#new[@]}" -eq 0 ]; then echo "mq-check: Rust tests ($cohort): no test reaches this change"; continue; fi
      run+=("${new[@]}" -- --exact "${names[@]}")
    fi
    echo "mq-check: Rust tests ($cohort): ${run[*]}"
    if [ -n "$dry" ]; then
      [ "$cohort" = workspace ] || new=() # asked of both cohorts, planned once
      echo "Summary $((${#new[@]} + ${#names[@]})) tests run" >>"$sel/nextest.log"
    else
      rust_red=1
      "${run[@]}" 2>&1 | tee -a "$sel/nextest.log"
      rust_red=
    fi
  done
}

# Fills $sel/web.tests with what CI's web step runs, and the PR's own tests.
web_selection() {
  local own="$sel/own.tests" list="$sel/web/web.tests" count
  git diff --name-only --no-renames --diff-filter=d "$pr_base...HEAD" -- 'web/tests/*.test.mjs' | sed 's,^web/,,' >"$own"
  mkdir -p "$sel/web"
  if [ -n "$integration" ]; then
    # The `CI (integration)` job: the permit's list, red as it is red there.
    python3 scripts/integration-permit.py "$integration" "$list" "$sel/web.glob"
    local glob t
    glob="$(cat "$sel/web.glob")"
    for t in $(cd web && compgen -G "$glob" || true); do
      grep -qxF "$t" "$list" || { echo "mq-check: $t matches the permit's web_tests_glob and is not in its web_tests: list it" >&2; return 1; }
    done
    while read -r t; do
      [ -f "web/$t" ] || { echo "mq-check: $t is listed in the permit file and does not exist" >&2; return 1; }
    done <"$list"
    echo "mq-check: web tests: the permit's list for $integration, as CI (integration)"
  else
    git show origin/testmap:testmap-web.json >"$sel/testmap-web.json" 2>/dev/null || rm -f "$sel/testmap-web.json"
    # 20 is testmap.mjs's UNKNOWN_TEST: a Web-Tests: trailer names no test file.
    CI="${CI:-1}" node web/scripts/testmap.mjs select "$sel/testmap-web.json" "$pr_base" "$sel/web" ||
      { [ $? != 20 ] || return 1; echo "the selection failed" >"$sel/web/FULL"; }
    count="$([ -e "$list" ] && wc -l <"$list" || echo 0)"
    if [ -e "$sel/web/FULL" ] || [ "$count" -gt "$MAX_LOCAL_WEB_FILES" ]; then
      [ -e "$sel/web/FULL" ] || echo "$count files, more than MAX_LOCAL_WEB_FILES ($MAX_LOCAL_WEB_FILES)" >"$sel/web/FULL"
      echo "mq-check: web tests: not the selection, which CI runs: $(paste -sd';' "$sel/web/FULL")"
      echo "mq-check: web tests: the PR's own new and edited files; CI runs the rest"
      : >"$list"
    else
      echo "mq-check: web tests: the selection, as CI"
    fi
  fi
  [ -e "$list" ] || : >"$list"
  # The rules over every test or source file (READS_TESTS and READS_SRC in
  # web/scripts/testmap.mjs: wait-caps, initorder and their kind) are never the PR's
  # own file, so the fallback above ran none of them, and #2236 and #2239 reached
  # review with a cap only CI's wait-caps caught (da-riuti). So a file they read
  # changed runs them, whatever the selection, first: no browser and no build, seconds.
  # By env: in argv it would be testmap.mjs's own, which then runs as the CLI.
  git diff --name-only --no-renames "$pr_base...HEAD" -- web >"$sel/web.changed"
  TESTMAP="$PWD/web/scripts/testmap.mjs" node --input-type=module -e '
      import { readFileSync } from "node:fs";
      const { rulesOver } = await import(process.env.TESTMAP);
      for (const t of rulesOver(readFileSync(0, "utf8").split("\n"))) console.log(t);' <"$sel/web.changed" >"$sel/rules.tests" ||
    { echo "mq-check: could not read the rules from web/scripts/testmap.mjs" >&2; return 1; }
  [ ! -s "$sel/rules.tests" ] ||
    echo "mq-check: web tests: the rules over every test or source file that read this change run first, with no build: $(paste -sd' ' "$sel/rules.tests")"
  # A use:act changed: the double-outline sweep's files, live (da-isvl4).
  [ -e "$sel/web/SWEEP" ] || : >"$sel/web/SWEEP"
  sort -u "$list" "$own" "$sel/web/SWEEP" >"$sel/web.tests"
  echo "mq-check: web tests: $(wc -l <"$sel/web.tests") files"
  sed 's/^/  /' "$sel/web.tests"
}

# At most two whole web suites run on the box at once (da-83eub): four cans'
# `--full` at once took it to load 45 on 24 cores, where the timing tests flake.
# So the full web run, the refinery's too, takes one of two box-wide slots, a
# lock file in /tmp, not $TMPDIR, which a caller may make its own (MQ_SLOT_DIR is
# the tests'), held by `flock` on an fd every child inherits, and the rest wait.
# The integration permit's list is a selection, as CI (integration) runs it, and
# takes none. The
# wait comes HERE, before anything mq-check times starts (the Rust half, the
# suite, the gate log's `ran=`); a caller's timeout around the whole script still
# counts it. The slot is held to the script's end, the Rust half included. The
# file is opened to read, which another uid may do where /tmp's
# protected_regular refuses it an append.
# Who holds slot file $1, said as mq-check waits on it (da-8vead): a process a
# suite leaked keeps the slot after its mq-check is gone, so each one with the
# file open, oldest first and five at most, by pid, start, cwd and command, and
# what the last mq-check to take it wrote beside it (`<slot>.who`).
slot_holders() {
  local f pids p n=0
  f=$(realpath -m "$1")
  [ -r "$f.who" ] && echo "  slot $2 last taken by mq-check $(cat "$f.who")"
  pids=$(find /proc/[0-9]*/fd -lname "$f" 2>/dev/null | cut -d/ -f3 | sort -u | paste -sd,) || true
  [ -n "$pids" ] || { echo "  slot $2: held by no process this user can see"; return 0; }
  for p in $(ps -o pid= --sort=start_time -p "$pids"); do
    n=$((n + 1))
    [ "$n" -le 5 ] || continue
    echo "  slot $2: pid $p since $(ps -o lstart= -p "$p"), in $(readlink "/proc/$p/cwd" || echo ?): $(ps -o args= -p "$p" | cut -c1-160)"
  done
  [ "$n" -le 5 ] || echo "  slot $2: and $((n - 5)) more"
}
web_slot() {
  command -v flock >/dev/null || { echo "mq-check: no flock here: the web suite runs without a slot"; return 0; }
  local n f since=$SECONDS said= told=
  while :; do
    for n in 1 2; do
      f="${MQ_SLOT_DIR:-/tmp}/datum-web-suite.slot$n"
      [ -e "$f" ] || : >>"$f" || true
      exec {slot}<"$f" || { echo "mq-check: cannot open $f: the web suite runs without a slot"; return 0; }
      if flock -n "$slot"; then
        echo "mq-check: took web suite slot $n of 2${said:+ after waiting $((SECONDS - since))s}"
        echo "$$ ($role, $(git branch --show-current)) since $(date +%H:%M:%S)" 2>/dev/null >"$f.who" || true
        return 0
      fi
      exec {slot}>&-
    done
    [ -n "$said" ] || { said=1; echo "mq-check: both web suite slots are taken; waiting for one, since $(date +%H:%M:%S)"; }
    if [ -z "$told" ] || [ $((SECONDS - told)) -ge 300 ]; then
      told=$SECONDS
      for n in 1 2; do slot_holders "${MQ_SLOT_DIR:-/tmp}/datum-web-suite.slot$n" "$n"; done
    fi
    sleep 2
  done
}
if [ -n "$web_full" ]; then
  if [ -n "$dry" ]; then echo "mq-check: the web suite would take one of two box-wide slots"; else web_slot; fi
fi

if [ -n "$can" ] && [ -z "$dry" ] && [ -n "$rust$web" ]; then
  renice -n 10 -p $$ >/dev/null || true
  gate_start=$SECONDS
fi

if [ -n "$rust" ]; then
  if [ -n "$dry" ]; then
    echo "mq-check: Rust changed — cargo xtask check lint, scripts/check-changed.sh --base $merge_base"
  else
    # CI's honesty gates (ci.yml, `cargo xtask check lint`): neither
    # check-changed.sh nor check.sh runs them, so #402 passed this gate and
    # failed CI on max-file-size (da-yl0oa). In-process scans, seconds.
    echo "mq-check: Rust changed — running cargo xtask check lint"
    cargo run -q -p xtask -- check lint
    echo "mq-check: Rust changed — running scripts/check-changed.sh --base $merge_base"
  fi
  # Asked of cargo, which looks in its home's bin as well as on PATH. The pin,
  # and the one platform it is built for, are install-nextest.sh's. The timeout
  # bounds its retries, which wait 255 s with no network.
  nextest_missing=
  if [ -z "$full" ]; then
    cargo nextest --version >/dev/null 2>&1 || nextest_missing=1
    pin="$(sed -n 's/^v=//p' scripts/install-nextest.sh)"
    if [ "$(uname -sm)" = "Linux x86_64" ] && ! cargo nextest --version 2>/dev/null | grep -x "release: $pin" >/dev/null; then
      cargo_home="${CARGO_HOME:-$HOME/.cargo}"
      if [ -n "$dry" ]; then
        echo "mq-check: would install cargo-nextest $pin into $cargo_home/bin"
        nextest_missing=
      else
        echo "mq-check: installing cargo-nextest $pin into $cargo_home/bin"
        if mkdir -p "$cargo_home/bin" && (flock 9 && timeout 120 bash scripts/install-nextest.sh) 9>"$cargo_home/.ci-install.lock"; then
          nextest_missing=
        else
          echo "mq-check: could not install cargo-nextest $pin"
        fi
      fi
    fi
  fi
  if [ -n "$full" ] || [ -n "$nextest_missing" ]; then
    [ -n "$full" ] || echo "mq-check: cargo-nextest is not installed, and a selection needs it: the closure's whole crates run"
    rust_asked=1
    if [ -z "$dry" ]; then
      rust_red=1
      MQ_CRATES="$sel/crates.ran" bash scripts/check-changed.sh --base "$merge_base"
      rust_red=
    fi
    [ -z "$dry" ] || echo "mq-check: Rust tests: the closure's whole crates"
  else
    [ -n "$dry" ] || bash scripts/check-changed.sh --base "$merge_base" --no-tests
    rust_tests
  fi
fi

# CI (integration) runs its list whatever changed; a crate is what the module
# those tests run on is built from.
if [ -n "$web" ] || { [ -n "$integration" ] && [ -n "$rust" ]; }; then
  if ! command -v pnpm >/dev/null 2>&1 || ! command -v node >/dev/null 2>&1; then
    node_bin="$(ls -d "$HOME"/.nvm/versions/node/*/bin 2>/dev/null | tail -1 || true)"
    export PATH="${node_bin:+$node_bin:}$HOME/.local/share/pnpm/bin:$HOME/.local/share/pnpm:$PATH"
  fi
  # The suite otherwise reads the box's load average and yields to it, which is
  # wrong for these two (da-x38v, da-9az39).
  [ -z "$refinery" ] || export DATUM_TEST_CONCURRENCY="${DATUM_TEST_CONCURRENCY:-6}"
  [ -z "$can" ] || export DATUM_TEST_CONCURRENCY=6
  if [ -n "$web_full" ]; then
    echo "mq-check: $([ -n "$full" ] && echo --full || echo 'DATUM_WEB_TESTS=all, and the diff touches crates/'): running the web check and suite"
    if [ -z "$dry" ]; then
      # web/tests/sync*.test.mjs pair with a native `datum` from target/debug
      # (or $CARGO_TARGET_DIR/debug — datumBinary() reads it too),
      # which nothing else builds on a web-only diff (CI's cargo step does). Built
      # every time, not only when missing: a stale one tests another tree's CLI,
      # and on a warm tree the build is a no-op (da-df5g9).
      cargo build -p datum-cli
      (cd web && pnpm install --frozen-lockfile && pnpm run check)
      web_red=1
      (cd web && DATUM_TEST_RAN="$sel/web.ran" pnpm test)
      web_red=
    else
      (cd web && find tests -name '*.test.mjs') >"$sel/web.ran"
    fi
  else
    web_selection
    if [ -z "$dry" ]; then
      (cd web && pnpm install --frozen-lockfile)
      if [ -s "$sel/rules.tests" ]; then
        mapfile -t rules <"$sel/rules.tests"
        rules_start=$SECONDS
        web_red=1
        cp "$sel/rules.tests" "$sel/web.ran"
        (cd web && node --test "${rules[@]}")
        web_red=
        echo "mq-check: the rules over every test or source file passed in $((SECONDS - rules_start))s"
      fi
      (cd web && pnpm run check)
      if [ -s "$sel/web.tests" ]; then
        cargo build -p datum-cli
        web_red=1
        sweep=$([ -s "$sel/web/SWEEP" ] && echo 1 || true)
        (cd web && DATUM_TEST_PR=1 DATUM_TEST_SWEEP="$sweep" DATUM_TEST_ONLY="$sel/web.tests" DATUM_TEST_RAN="$sel/web.ran" pnpm test)
        web_red=
      fi
    else
      cat "$sel/rules.tests" "$sel/web.tests" >"$sel/web.ran"
    fi
  fi
fi

if [ -z "$rust$web" ]; then
  echo "mq-check: nothing under crates/ or web/ changed since $merge_base — nothing to run"
fi
