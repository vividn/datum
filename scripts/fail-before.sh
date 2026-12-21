#!/usr/bin/env bash
# FAIL-BEFORE, A REPORT AND NEVER A RED (da_flrfm50p; vividn, 2026-12-10:
# «report, only run on tests that have been added or changed»). The last step of
# ci.yml's `CI (cargo)` (`rust`) and of `CI (web)` (`web`), once the job's own
# tests passed: the tests this PR adds or changes, Rust by name and web by file,
# run on the PR's parent, the base the gate merged it with. One that passes there
# may not test the change, but a correct PR can have one (a missing test added, a
# test moved), so it is named in the PR's fail-before comment, with why it was
# picked and whether only its retry passed, and this always exits 0: an error
# says so in the report. It checks the parent out in place, over the job's tree,
# so the parent's build reuses the job's. The report is the step's output `says`,
# which the job hands to `CI (cargo + web)`, and scripts/fail-before-comment.py
# there writes the comment: no token reaches the tests run here.
#
#   BASE_SHA=<parent> scripts/fail-before.sh rust|web
set -uo pipefail
half=$1
out=${RUNNER_TEMP:-$(mktemp -d)}/fail-before-$half
mkdir -p "$out" && : > "$out/passed"
parent=$BASE_SHA
tree=$(git rev-parse HEAD)

# Exit 0 only when a test ran and passed, its retry included (nextest's FLAKY).
judge() {
    feat=() && [ "$1" != datum-commands ] || feat=(--features e2e-full)
    cargo nextest run --locked --no-fail-fast --no-tests=fail --retries 1 --final-status-level flaky \
        -p "$1" "${feat[@]}" -E "test(/(^|::)$2\$/)" < /dev/null > "$out/log" 2>&1
    code=$? && cat "$out/log"
}

# One file laid at a time, so a test's verdict is its file's and not another's
# that does not build there; when its file's other new tests keep it from
# building (nextest's 101 is a build failure; a failed test is 100), it is run
# once more with them taken out.
rust() {
    cargo run --locked -q -p xtask -- fail-before "$parent" "$out" || return 1
    [ -s "$out/rust.tests" ] || return 0
    git checkout -q -f --detach "$parent" || return 1
    laid=
    while IFS=$'\t' read -r pkg name file why; do
        if [ "$file" != "$laid" ]; then
            [ -z "$laid" ] || git checkout -q "$parent" -- "$laid" 2>/dev/null || rm -f "$laid"
            mkdir -p "$(dirname "$file")" && cp "$out/lay/$file" "$file" && laid=$file || return 1
        fi
        judge "$pkg" "$name"
        if [ "$code" = 101 ] && [ "$(cut -f3 "$out/rust.tests" | grep -cxF "$file")" -gt 1 ]; then
            cp "$out/alone/$name/$file" "$file" || return 1
            judge "$pkg" "$name"
            cp "$out/lay/$file" "$file" || return 1
        fi
        case $code in
            0) retried= && ! grep -qE '^ *FLAKY ' "$out/log" || retried=', passed only on its retry'
               echo "- \`$name\` in \`$file\`: $why$retried" >> "$out/passed" ;;
            100|101|4) echo "fails on the parent ($code): $pkg $name" ;;
            *) echo "nextest ended $code on $name"; return 1 ;;
        esac
    done < "$out/rust.tests"
}

web() {
    git diff --name-status --no-renames --diff-filter=AM "$parent" HEAD -- ':(glob)web/tests/**/*.test.mjs' \
        | grep -v '/fixtures/' > "$out/web.tests"
    [ -s "$out/web.tests" ] || return 0
    while read -r st f; do mkdir -p "$out/lay/$(dirname "$f")" && cp "$f" "$out/lay/$f" || return 1; done < "$out/web.tests"
    awk '{ sub(/^web\//, "", $2); print $2 }' "$out/web.tests" > "$out/only"
    git checkout -q -f --detach "$parent" && cp -r "$out/lay/." . || return 1
    cd web && pnpm install --frozen-lockfile || return 1
    # The run's exit says nothing here (its build makes the parent's module):
    # its closing table does, `<secs> s <mark> tests/<file>`, a space for a
    # pass and ↻ for a retry's. A file it skips (a debug widget's) is not run.
    DATUM_TEST_ONLY="$out/only" DATUM_TEST_BAIL=0 pnpm test 2>&1 | tee "$out/log"
    grep -q 'slowest first' "$out/log" || return 1
    while read -r st f; do
        t=${f#web/}
        mark=$(awk -v t="$t" '$2 == "s" && $NF == t { print (NF == 3 ? "pass" : $3) }' "$out/log")
        if [ "$st" = A ]; then why=added; else why=changed; fi
        case $mark in
            pass) echo "- \`$f\`: $why" >> "$out/passed" ;;
            ↻) echo "- \`$f\`: $why, passed only on its retry" >> "$out/passed" ;;
            '') echo "$f: not run on the parent" ;;
        esac
    done < "$out/web.tests"
}

if ( "$half" ); then
    n=$( { cat "$out/rust.tests" "$out/web.tests" 2>/dev/null || :; } | grep -c .)
    if [ "$n" = 0 ]; then says="the PR adds or changes none."
    elif [ -s "$out/passed" ]; then says=$(printf 'of the %s it adds or changes, these pass on the parent:\n%s' "$n" "$(cat "$out/passed")")
    else says="none of the $n it adds or changes passes on the parent."
    fi
else
    says="this check errored, so it says nothing: see the job's last step."
fi
echo "$half: $says"
# The tree as the job had it, for anything after (though nothing should follow).
git checkout -q -f --detach "$tree" || echo "::warning::could not put the PR's tree back"
[ -z "${GITHUB_OUTPUT:-}" ] || printf 'says<<FAIL_BEFORE_EOF\n%s\nFAIL_BEFORE_EOF\n' "$says" >> "$GITHUB_OUTPUT"
exit 0
