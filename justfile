# datum — task runner
#
# The package manager lives in one variable so switching it is one line here
# plus the lockfile and CI, rather than a sweep across every recipe.
pm := "pnpm"

web := justfile_directory() / "web"

set shell := ["bash", "-c"]
set dotenv-load := true

# List the recipes (default when you type bare `just`).
default:
    @just --list

# --- web app -------------------------------------------------------------

# ~1 min warm. The output is byte-reproducible across machines as of the rust-src
# pin. Nothing commits it (da-0qa4x): `pnpm dev`/`build`/`test` already fetch or
# build it through web/scripts/ensure-wasm.mjs; this forces a build.
#
# Rebuild the real CLI for the browser into web/src/lib/wasm/datum-cli.wasm.
wasm:
    cd {{web}} && {{pm}} run build:cli-wasm

build:
    cd {{web}} && {{pm}} run build

dev:
    cd {{web}} && {{pm}} run dev

preview: build
    cd {{web}} && {{pm}} run preview

test:
    cd {{web}} && {{pm}} test

check:
    cd {{web}} && {{pm}} run check

install:
    cd {{web}} && {{pm}} install

# --- sandbox -------------------------------------------------------------

# Build this checkout and print a `d` function that runs it in a fresh scratch
# dir: `eval "$(just sandbox)"`, then `d occur coffee`. The build talks on
# stderr, so stdout is the function alone, and it names the binary by absolute
# path, since a `cd` would move `$PWD`. HOME itself is scratch, not only
# DATUM_HOME: a binary carries migrations, and a run with only DATUM_HOME set
# has migrated a real database here before; the XDG dirs too, which a backup
# timer and `datum install` read where they are set. DATUM_SYNC_NO_DAEMON
# because a first `sync chain invite` or `join` installs a systemd or launchd
# user unit, which outlives the scratch dir and runs outside it.
sandbox:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -p datum-cli >&2
    T=$(mktemp -d -t datum-sandbox.XXXXXX)
    echo "datum sandbox in $T (remove: rm -rf $T)" >&2
    printf 'd() { HOME=%q DATUM_HOME=%q DATUM_CONFIG_HOME=%q XDG_CONFIG_HOME=%q XDG_DATA_HOME=%q DATUM_SYNC_NO_DAEMON=1 %q --db try "$@"; }\n' \
        "$T" "$T/data" "$T/config" "$T/.config" "$T/.local/share" "{{justfile_directory()}}/target/debug/datum"

# --- deploy --------------------------------------------------------------

# Build and upload to the bucket. Run `just verify` after.
deploy: build
    {{web}}/deploy.sh --yes

# The same thing without writing: prints exactly what would change.
deploy-dry: build
    {{web}}/deploy.sh

# What a deep link must do is SERVE THE APP, which is not the same as
# returning 200: S3 website hosting serves the error document with the ERROR
# status, so `/nowview` comes back as 404 carrying the full app HTML, and the
# browser routes client-side. Asserting 200 there failed against a correctly
# configured bucket for an hour on 2026-09-08 and sent vividn to re-check a
# setting that was already right.
#
# So: `/` must be 200, and `/nowview` must return the app — checked by content,
# with `/`'s own body as the reference rather than a string I chose.
#
# Check what the live site serves, from outside. Run after every deploy.
verify:
    #!/usr/bin/env sh
    # No `set -e`: curl exits non-zero when the host never answers, and under
    # `set -e` that killed the recipe before it printed anything — losing the
    # diagnostic in exactly the case it exists for.
    set -u
    root_code=$(curl -sS -o /tmp/dd-root.html -m 10 -w '%{http_code}' https://datum.day/ 2>/dev/null || true)
    deep_code=$(curl -sS -o /tmp/dd-deep.html -m 10 -w '%{http_code}' https://datum.day/nowview 2>/dev/null || true)
    same=$(cmp -s /tmp/dd-root.html /tmp/dd-deep.html && echo yes || echo no)
    app=$(grep -c '_app/immutable' /tmp/dd-root.html 2>/dev/null || echo 0)
    printf '  /           %s\n' "${root_code:-000}"
    printf '  /nowview    %s   (a 404 here is EXPECTED — see above)\n' "${deep_code:-000}"
    printf '  /nowview serves the same bytes as /   %s\n' "$same"
    printf '  / looks like the built app            %s script refs\n' "$app"
    printf '\n  000 -> nothing answered: DNS, the CNAME, or the origin is not up\n'
    printf '  403 -> objects are not publicly readable: fix the bucket policy\n'
    printf '  /nowview differing from / -> the bucket error document is not index.html\n'
    [ "${root_code:-000}" = 200 ] && [ "$same" = yes ] && [ "$app" -gt 0 ]
