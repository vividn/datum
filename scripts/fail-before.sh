#!/usr/bin/env bash
# FAIL-BEFORE, A REPORT AND NEVER A RED (da_flrfm50p; vividn, 2026-12-10:
# «report, only run on tests that have been added or changed»). The last step of
# ci.yml's `CI (cargo)` (`rust`) and of `CI (web)` (`web`), once the job's own
# tests passed: the tests this PR adds or changes, Rust by name and web by file,
# run on the PR's parent, the base the gate merged it with. One that passes there
# may not test the change, but a correct PR can have one (a missing test added, a
# test moved), so it is named in the PR's fail-before comment, with why it was
# picked and whether only its retry passed (each web file with its outcome,
# da_s8nla3ax: «not run» is no «fails»), and this always exits 0: an error
# says so in the report. It checks the parent out in place, over the job's tree,
# so the parent's build reuses the job's. The report is the step's output `says`,
# which the job hands to `CI (cargo + web)`, and scripts/fail-before-comment.py
# there writes the comment: no token reaches the tests run here.
#
#   BASE_SHA=<parent> scripts/fail-before.sh rust|web
set -uo pipefail
half=$1
out=${RUNNER_TEMP:-$(mktemp -d)}/fail-before-$half
mkdir -p "$out" && : > "$out/outcomes" && : > "$out/says"
parent=$BASE_SHA
tree=$(git rev-parse HEAD)

rust() { cargo run --locked -q -p xtask -- fail-before "$parent" "$out"; }

web() {
    git diff --name-status --no-renames --diff-filter=AM "$parent" HEAD -- ':(glob)web/tests/**/*.test.mjs' \
        | grep -v '/fixtures/' > "$out/web.tests"
    [ -s "$out/web.tests" ] || return 0
    while read -r st f; do mkdir -p "$out/lay/$(dirname "$f")" && cp "$f" "$out/lay/$f" || return 1; done < "$out/web.tests"
    awk '{ sub(/^web\//, "", $2); print $2 }' "$out/web.tests" > "$out/only"
    git checkout -q -f --detach "$parent" && cp -r "$out/lay/." . || return 1
    cd web && pnpm install --frozen-lockfile || return 1
    # The run's exit says nothing here (its build makes the parent's module):
    # its `slowest first` table does, `<secs> s <mark> tests/<file>`, a space for a
    # pass, ↻ for a retry's, ✗ for a fail. A file it skips (a debug widget's) or
    # that never completed has no row.
    DATUM_TEST_ONLY="$out/only" DATUM_TEST_BAIL=0 pnpm test 2>&1 | tee "$out/log"
    grep -q 'slowest first' "$out/log" || return 1
    while read -r st f; do
        t=${f#web/}
        mark=$(awk -v t="$t" '/^test: / { on = /slowest first/ } on && $2 == "s" && $NF == t { print (NF == 3 ? "pass" : $3) }' "$out/log")
        if [ "$st" = A ]; then why=added; else why=changed; fi
        case $mark in
            pass) mark=passes ;;
            ↻) mark="passes, only on its retry" ;;
            ✗) mark=fails ;;
            *) mark="not run, or never completed" ;;
        esac
        echo "- \`$f\` ($why): $mark" >> "$out/outcomes"
    done < "$out/web.tests"
}

if ( "$half" ); then
    n=$(cat "$out/web.tests" 2>/dev/null | grep -c .)
    if [ -s "$out/says" ]; then says=$(cat "$out/says") # rust's, whole (xtask/src/fail_before.rs)
    elif [ "$n" = 0 ]; then says="the PR adds or changes none."
    else says=$(printf 'of the %s it adds or changes, %s pass on the parent:\n%s' "$n" "$(grep -c ': passes' "$out/outcomes")" "$(cat "$out/outcomes")")
    fi
else
    says="this check errored, so it says nothing: see the job's last step."
fi
echo "$half: $says"
# The tree as the job had it, for anything after (though nothing should follow).
git checkout -q -f --detach "$tree" || echo "::warning::could not put the PR's tree back"
[ -z "${GITHUB_OUTPUT:-}" ] || printf 'says<<FAIL_BEFORE_EOF\n%s\nFAIL_BEFORE_EOF\n' "$says" >> "$GITHUB_OUTPUT"
exit 0
