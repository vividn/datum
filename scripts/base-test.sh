#!/usr/bin/env bash
# IS THIS RED MINE? One web test file run N times (3) at the merge base with
# origin/staging and N times at HEAD, side by side (da_qtffywgm):
#
#   scripts/base-test.sh tests/FILE.test.mjs [xN] [--staging]
#
# --staging takes origin/staging's tip as the base. Each side is a clean
# worktree of its own, built once, and the runs go one at a time, base then
# head, so the box's load falls on both alike. Both borrow this checkout's
# node_modules and wasm module (a can's pnpm store is read-only), so a base with
# another lockfile or other crates is refused, never installed or built for. It gives no verdict: the two columns are the answer, with the load
# each run started at, since on a loaded box a web test times out on its own.
#
# A run is web/scripts/test.mjs's, whose own retry of a failed file is neither
# read nor counted, though a FAIL's seconds hold it.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD file='' n=3 staging=''
die() { echo "base-test: $*" >&2; exit 2; }
for a in "$@"; do
    case $a in
        --staging) staging=1 ;;
        x[1-9] | x[1-9][0-9]) n=${a#x} ;;
        *.test.mjs) file=tests/${a##*tests/} ;;
        *) die "usage: base-test.sh tests/FILE.test.mjs [xN] [--staging]" ;;
    esac
done
[ -n "$file" ] || die "usage: base-test.sh tests/FILE.test.mjs [xN] [--staging]"
git diff --quiet HEAD || die "uncommitted changes: the head is run from its commit, so commit them first"
git fetch -q --no-tags origin +refs/heads/staging:refs/remotes/origin/staging || echo "base-test: could not fetch; reading the origin/staging this clone has"
declare -A sha
sha[head]=$(git rev-parse HEAD)
if [ -n "$staging" ]; then sha[base]=$(git rev-parse origin/staging); else sha[base]=$(git merge-base HEAD origin/staging); fi

for s in base head; do
    git cat-file -e "${sha[$s]}:web/$file" 2>/dev/null || die "$file is not in the $s (${sha[$s]:0:9}): nothing to compare"
done
[ -d web/node_modules ] || die "no web/node_modules to borrow: run pnpm install in web/ first"
node web/scripts/ensure-wasm.mjs
git diff --quiet "${sha[base]}" HEAD -- "web/$file" || echo "base-test: $file differs between the two: each side runs its own"

tmp=$(mktemp -d "${TMPDIR:-/tmp}/base-test.XXXXXX")
trap 'for s in base head; do git worktree remove --force "$tmp/$s" 2>/dev/null || true; done
    compgen -G "$tmp/*.log" >/dev/null || rm -rf "${tmp:?}"' EXIT
trap 'exit 130' INT TERM HUP
echo "$file" > "$tmp/only"
for s in base head; do
    git worktree add -q --detach "$tmp/$s" "${sha[$s]}"
    cmp -s web/node_modules/.pnpm/lock.yaml "$tmp/$s/web/pnpm-lock.yaml" ||
        die "can't: the $s's (${sha[$s]:0:9}) web/pnpm-lock.yaml is not the one web/node_modules was installed from"
    # Not $app and .vite-temp, which svelte-kit and vite write for one tree.
    mkdir -p "$tmp/$s/web/node_modules" "$tmp/$s/web/src/lib/wasm"
    ln -s "$root"/web/node_modules/{.bin,.pnpm,@*,[a-z]*} "$tmp/$s/web/node_modules/"
    cp -p web/src/lib/wasm/* "$tmp/$s/web/src/lib/wasm/"
    # Anything but «kept» is another module than this checkout's, whose native
    # `datum` the sync tests would still run.
    wasm=$(node "$tmp/$s/web/scripts/ensure-wasm.mjs" --fetch-only) || true
    [[ $wasm == *"ensure-wasm: kept"* ]] || die "can't: the $s's (${sha[$s]:0:9}) crates are not the ones this checkout's wasm module was built from"
done

# The sync tests pair with a native `datum`, which both sides take from here.
export CARGO_TARGET_DIR
CARGO_TARGET_DIR=$(realpath -m "${CARGO_TARGET_DIR:-target}")
if grep -q 'support/sync' "$tmp"/{base,head}/web/"$file"; then cargo build -q --locked -p datum-cli; fi

declare -A pid
for s in base head; do
    (cd "$tmp/$s/web" && DATUM_TEST_LEVERS=1 exec node node_modules/vite/bin/vite.js build) > "$tmp/$s-build.log" 2>&1 &
    pid[$s]=$!
done
for s in base head; do
    wait "${pid[$s]}" || { tail -20 "$tmp/$s-build.log"; die "the $s did not build: $tmp/$s-build.log"; }
done

# Each failed test of a log's first attempt: its name, where in the file it
# failed (else where it is declared), and its message, 20 lines at most.
failures() {
    awk -v f="web/$file:" '
        function indent(s) { match(s, /^ */); return RLENGTH }
        function at(s) { s = substr(s, index(s, f) + length(f)); sub(/[^0-9].*/, "", s); return s }
        /^TAP version/ && seen++ { exit }
        /^ *not ok [0-9]+ - / && !/ # (TODO|SKIP)/ {
            name = $0; sub(/^ *not ok [0-9]+ - /, "", name)
            on = 1; line = frame = type = msg = ""; lines = 0; ind = indent($0) + 2; next
        }
        !on { next }
        text && (indent($0) > ind || /^ *$/) { if (/[^ ]/ && lines++ < 20) msg = msg "\n        " substr($0, ind + 3); next }
        { text = 0 }
        /^ *location: / && index($0, f) { line = at($0) }
        /^ *failureType: / { type = $2 }
        /^ *error: \|/ { text = 1 }
        /^ *error: [^|]/ { msg = $0; sub(/^ *error: /, "\n        ", msg) }
        index($0, f) && /file:/ && !frame { frame = at($0) }
        /^ *\.\.\.$/ { on = 0; if (type !~ /subtestsFailed/) print "    " name "\n      " f (frame ? frame : line) msg }
    ' "$1"
}

cores=$(nproc)
declare -A cell failed=([base]=0 [head]=0) ran=([base]=0 [head]=0)
for i in $(seq "$n"); do
    for s in base head; do
        log=$tmp/$s-$i.log load=$(cut -d' ' -f1 /proc/loadavg) t=$SECONDS code=0
        # No known flake: a listed file that passes its retry would exit 0.
        (cd "$tmp/$s/web" && DATUM_KNOWN_FLAKES=/dev/null DATUM_TEST_ONLY="$tmp/only" node scripts/test.mjs) > "$log" 2>&1 || code=$?
        said=$(failures "$log")
        if ! grep -q 'slowest first' "$log"; then
            mark='no result' said=$(tail -20 "$log")
        else
            ran[$s]=$((ran[$s] + 1)) mark=pass
            if [ $code != 0 ]; then
                mark=FAIL failed[$s]=$((failed[$s] + 1))
                [ -n "$said" ] || said=$(grep '^test: ' "$log")
            fi
        fi
        cell[$s$i]="$mark, $((SECONDS - t)) s, load $load"
        echo "$s $i: ${cell[$s$i]}"
        [ "$mark" = pass ] || echo "$said"
    done
done

echo
echo "$file, load is of $cores cores; logs in $tmp"
row() { printf '%-8s %-32s %s\n' "$@"; }
row run "base ${sha[base]:0:9}${staging:+ (staging)}" "head ${sha[head]:0:9}"
for i in $(seq "$n"); do row "$i" "${cell[base$i]}" "${cell[head$i]}"; done
row failed "${failed[base]} of ${ran[base]}" "${failed[head]} of ${ran[head]}"
uptime
