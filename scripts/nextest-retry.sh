#!/usr/bin/env bash
# EVERY FAILED RUST TEST RETRIED ONCE, NEVER SILENTLY (da_bop9hspo). Runs the
# `cargo nextest run …` it is given with `--retries 1`, then for each test that
# failed once and passed its retry (nextest's FLAKY) prints `RETRIED <test>
# (<issue>)` as a warning when the known-flakes file lists it, or `flaky,
# unlisted: <test>` and exits 1 when it does not. A test failing twice fails
# nextest, as before. nextest itself exits 0 on a flake, so this fails closed:
# a summary counting more flaky tests than FLAKY lines found is red.
#
#   [DATUM_KNOWN_FLAKES=<file>] scripts/nextest-retry.sh cargo nextest run … [-- …]
set -uo pipefail
flakes=${DATUM_KNOWN_FLAKES:-$(dirname "$0")/known-flakes.txt}
# `<test> <issue>`, the rule web/scripts/test.mjs holds the file to as well.
bad=$(grep -vnE '^\s*(#|$)' "$flakes" | grep -vE '^[0-9]+:\s*\S+\s+\S+\s*$') &&
    { echo "$flakes wants '<test> <issue>' lines; got: $bad" >&2; exit 2; }
log=$(mktemp) && trap 'rm -f "$log"' EXIT
# The flags go before any `--`, past which the words are the test binary's.
retry=(--retries 1 --final-status-level flaky)
args=() put=
for a in "$@"; do
    [ -z "$put" ] && [ "$a" = -- ] && args+=("${retry[@]}") put=1
    args+=("$a")
done
[ -n "$put" ] || args+=("${retry[@]}")
"${args[@]}" 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
# Real nextest 0.9.146: `   FLAKY 2/2 [   0.006s] (3/4) fl m::flaky_a` and the
# summary `     Summary [   0.014s] 4 tests run: 3 passed (2 flaky), 1 failed`.
# With a slow test beside it the parentheses read `(3 slow, 1 flaky)`.
sed -i 's/\x1b\[[0-9;]*m//g' "$log"
found=$(awk '/^ *FLAKY [0-9]+\/[0-9]+ \[/ { print $NF }' "$log")
counted=$(grep -oE '[0-9]+ flaky\)' "$log" | tail -1 | tr -dc 0-9)
if [ "${counted:-0}" != "$(grep -c . <<< "$found")" ] && [ -n "$found$counted" ]; then
    echo "::error::nextest counted ${counted:-0} flaky tests and this read $(grep -c . <<< "$found") FLAKY lines: red, since a flake it cannot name could be unlisted"
    [ "$status" != 0 ] || status=1
fi
grep -qE '^ *Summary \[.*[0-9]+ tests? run:' "$log" || [ "$status" != 0 ] || {
    echo "::error::nextest passed and this read no Summary line: red, since its flakes went unread"
    status=1
}
for t in $found; do
    issue=$(awk -v t="$t" '$1 == t { print $2; exit }' "$flakes")
    if [ -n "$issue" ]; then
        echo "::warning::RETRIED $t ($issue)${GITHUB_RUN_NUMBER:+ in run $GITHUB_RUN_NUMBER}: failed once, passed its retry"
    else
        echo "flaky, unlisted: $t (failed once, passed its retry; not in $flakes, so this run stays red)"
        [ "$status" != 0 ] || status=1
    fi
done
exit "$status"
