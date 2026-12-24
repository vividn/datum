#!/usr/bin/env bash
# CI's shared cache (da_3ix3uldz): sccache's objects, the cargo registry and the
# pnpm store, in one prefix of an S3 bucket. No CI job ever holds its write key.
#
# Why. Forgejo hands a same-repo pull_request job the repo's secrets, and any
# job names its own runs-on (ci.yml's is an expression a PR can edit), so a
# key kept as a secret or on a runner reaches a PR's code. A Forgejo job's OIDC
# token (v15 and later) does not fix it either: it proves which event started
# the job, not what touched the runner before, and a PR job on the persistent
# staging runner can leave behind what a later push job then uploads (ístina,
# 12-17). So the WRITER is outside the runners, on a host no job can reach: it
# builds each new staging and main tip (reviewed code only) with no key, as one
# uid (`build`), and a second uid holding the key uploads what that build left
# (`upload`), so no build.rs or proc-macro ever runs beside the key. Every job,
# push or PR, reads with a read-only key, or none where the prefix is public.
#
# The ship gives a job, and the writer gives its uploader:
#   CI_CACHE_ENDPOINT  https://… (path-style: <endpoint>/<bucket>/<key>)
#   CI_CACHE_BUCKET, CI_CACHE_REGION, CI_CACHE_PREFIX
#   CI_CACHE_KEY_ID, CI_CACHE_SECRET  read-only on a ship, read-write on the
#                                     writer's upload uid alone; both empty reads unsigned
# None set, a job's read commands say so and exit 0: a cache never fails the gate.
#
#   ci-cache.sh sccache          (job) start sccache read-only, export RUSTC_WRAPPER
#   ci-cache.sh cargo-registry   (job) unpack the registry for Cargo.lock into ~/.cargo
#   ci-cache.sh pnpm-store DIR   (job) unpack the store for web/pnpm-lock.yaml into DIR
#   ci-cache.sh build OUT        (writer, no key) build the tip, leave the objects in OUT
#   ci-cache.sh upload OUT LOG   (writer, the key) put OUT's objects not in LOG, append them
#
# The writer runs `upload` from its own pinned copy of this file, not the tip's.
set -euo pipefail

sccache_v=0.19.0
sccache_sha=aa73c7270c997894038c0d8f0d297865f57569e1687883322bc431713d4bb9dd
prefix=${CI_CACHE_PREFIX:-ci-cache}
lock_key() { echo "$1-$(sha256sum "$2" | cut -c1-16).tar.gz"; }

# curl to <endpoint>/<bucket>/<prefix>/<key>, SigV4-signed when a key is given;
# the credentials go on stdin's config, never on the command line.
s3() {
    local key=$1; shift
    local url="$CI_CACHE_ENDPOINT/$CI_CACHE_BUCKET/$prefix/$key"
    if [ -n "${CI_CACHE_KEY_ID:-}" ]; then
        printf 'user = "%s:%s"\n' "$CI_CACHE_KEY_ID" "$CI_CACHE_SECRET" |
            curl -sSf --retry 3 -K - --aws-sigv4 "aws:amz:${CI_CACHE_REGION:-us-east-1}:s3" "$@" "$url"
    else curl -sSf --retry 3 "$@" "$url"; fi
}
configured() { [ -n "${CI_CACHE_ENDPOINT:-}" ] && [ -n "${CI_CACHE_BUCKET:-}" ] || { echo "no CI cache on this runner"; return 1; }; }

# The pinned sccache into ~/.cargo/bin, read from DATUM_TOOLCHAIN_CACHE first,
# as scripts/install-nextest.sh installs nextest. The caller holds its lock.
install_sccache() {
    sccache --version 2>/dev/null | grep -qx "sccache $sccache_v" && return
    local name=sccache-v$sccache_v-x86_64-unknown-linux-musl tmp
    tmp=$(mktemp -d "$HOME/.cargo/.sccache.XXXXXX")
    if [ -n "${DATUM_TOOLCHAIN_CACHE:-}" ] && [ -f "$DATUM_TOOLCHAIN_CACHE/$name.tar.gz" ]; then
        cp "$DATUM_TOOLCHAIN_CACHE/$name.tar.gz" "$tmp/"
    else
        curl -LsSf --retry 8 --retry-all-errors -o "$tmp/$name.tar.gz" \
            "https://github.com/mozilla/sccache/releases/download/v$sccache_v/$name.tar.gz"
    fi
    echo "$sccache_sha  $tmp/$name.tar.gz" | sha256sum -c --status || { echo "$name: not sha256 $sccache_sha" >&2; rm -rf "$tmp"; return 1; }
    tar zxf "$tmp/$name.tar.gz" -C "$tmp"
    mv "$tmp/$name/sccache" "$HOME/.cargo/bin/sccache"
    rm -rf "$tmp"
}

# The basedir strips the checkout's path from every key, so the writer's build
# and a job hit whatever directory each ran in. The server listens on a socket
# in $1, not sccache's one TCP port, which two jobs on a box would share.
sccache_env() {
    export SCCACHE_BASEDIRS=$PWD SCCACHE_IDLE_TIMEOUT=0 SCCACHE_SERVER_UDS=$1/sccache.sock SCCACHE_ERROR_LOG=$1/sccache.log
}

# Unpack TARBALL's TOP directories into DEST, each only where DEST lacks it.
# The writer's build packed it, so it is read as hostile: every member must be
# a regular file or a directory under one of the TOPs, with no `..`. Each is
# extracted beside DEST and renamed into place, so a cargo or pnpm reading
# DEST meanwhile never sees a half-written file.
unpack() {
    local tarball=$1 dest=$2 t n ok stage; shift 2
    # No `grep -q`: it would exit at the first match, tar die of SIGPIPE, and
    # under pipefail the refusal not run.
    tar tvzf "$tarball" | cut -c1 | grep -v '[-d]' >/dev/null && { echo "refused: a member is not a file or a directory" >&2; return 1; }
    while IFS= read -r n; do
        ok=; for t in "$@"; do case $n in "$t" | "$t"/*) ok=1 ;; esac; done
        [[ $ok && $n != /* && ! $n =~ (^|/)\.\.(/|$) ]] || { echo "refused: $n" >&2; return 1; }
    done < <(tar tzf "$tarball")
    mkdir -p "$dest"; stage=$(mktemp -d "$dest/.ci-cache.XXXXXX")
    tar xzf "$tarball" -C "$stage" --no-same-owner --no-same-permissions -- "$@" &&
        for t in "$@"; do
            if [ -e "$dest/$t" ]; then echo "$dest/$t is there already: kept"
            else mkdir -p "$(dirname "$dest/$t")" && mv -T "$stage/$t" "$dest/$t" && echo "$dest/$t from the cache"; fi
        done
    local rc=$?; rm -rf "$stage"; return $rc
}

case ${1:-} in
sccache)
    configured || exit 0
    install_sccache || { echo "::warning::sccache not installed: compiling uncached"; exit 0; }
    sccache_env "$(mktemp -d /tmp/sccache.XXXXXX)"  # a socket's path is at most 107 bytes
    export SCCACHE_BUCKET=$CI_CACHE_BUCKET SCCACHE_ENDPOINT=$CI_CACHE_ENDPOINT SCCACHE_REGION=${CI_CACHE_REGION:-us-east-1} \
        SCCACHE_S3_KEY_PREFIX=$prefix/sccache SCCACHE_S3_RW_MODE=READ_ONLY
    if [ -n "${CI_CACHE_KEY_ID:-}" ]; then export AWS_ACCESS_KEY_ID=$CI_CACHE_KEY_ID AWS_SECRET_ACCESS_KEY=$CI_CACHE_SECRET
    else export SCCACHE_S3_NO_CREDENTIALS=true; fi
    # 9>&-: the daemon must not keep the caller's install lock.
    if sccache --start-server 9>&- && sccache --show-stats >/dev/null; then
        sccache --show-stats | grep -i "cache location" || true
        printf 'RUSTC_WRAPPER=sccache\nSCCACHE_SERVER_UDS=%s\n' "$SCCACHE_SERVER_UDS" >> "$GITHUB_ENV"
    else echo "::warning::sccache did not start: compiling uncached"; fi ;;
cargo-registry)
    configured || exit 0
    # ~/.cargo is the runner's, shared by its jobs: the caller holds the install
    # lock, and this takes cargo's own package lock, which every cargo takes.
    tmp=$(mktemp)
    if s3 "deps/$(lock_key cargo Cargo.lock)" -o "$tmp"; then
        mkdir -p "$HOME/.cargo"
        flock -w 120 "$HOME/.cargo/.package-cache" bash -c "$(declare -f unpack); unpack \"\$@\"" _ \
            "$tmp" "$HOME/.cargo" registry/index registry/cache || echo "the cached cargo registry not unpacked"
    else echo "no cached cargo registry for this Cargo.lock"; fi
    rm -f "$tmp" ;;
pnpm-store)
    configured || exit 0
    tmp=$(mktemp)
    if s3 "deps/$(lock_key pnpm web/pnpm-lock.yaml)" -o "$tmp"; then
        unpack "$tmp" "$(dirname "$2")" "$(basename "$2")" || echo "the cached pnpm store not unpacked"
    else echo "no cached pnpm store for this lockfile"; fi
    rm -f "$tmp" ;;
build)
    # The compiles ci.yml's cargo battery makes, with its flags and its env,
    # into a disk cache in OUT; a failing step still leaves what it compiled.
    out=$(realpath -m "$2"); mkdir -p "$out/deps"
    sccache_env "$(mktemp -d /tmp/sccache.XXXXXX)"
    export SCCACHE_DIR=$out/sccache SCCACHE_CACHE_SIZE=50G RUSTC_WRAPPER=sccache \
        CARGO_INCREMENTAL=0 CARGO_TERM_COLOR=always RUST_BACKTRACE=1
    cargo clippy --locked --workspace --all-targets -- -D warnings || true
    cargo build --locked --workspace --all-targets || true
    cargo build --locked --target wasm32-unknown-unknown -p datum-parse --no-default-features || true
    cargo test --locked --workspace --no-run || true
    cargo test --locked -p datum-commands --test e2e --features e2e-full --no-run || true
    cargo build --locked -p xtask || true
    cargo build --locked -p datum-cli || true   # the web job's own build: its features may differ from the workspace's
    sccache --show-stats; sccache --stop-server || true
    cargo fetch --locked
    tar czf "$out/deps/$(lock_key cargo Cargo.lock)" -C "${CARGO_HOME:-$HOME/.cargo}" registry/index registry/cache
    store=$(mktemp -d)
    (cd web && pnpm fetch --frozen-lockfile --store-dir "$store")
    # `pnpm store path` names the store's version directory (v11): packed by
    # that name, which the job unpacks beside its own store path.
    v=$(cd web && pnpm store path --store-dir "$store")
    tar czf "$out/deps/$(lock_key pnpm web/pnpm-lock.yaml)" -C "$(dirname "$v")" "$(basename "$v")"
    rm -rf "$store" ;;
upload)
    configured
    out=$(realpath "$2") log=$3; touch "$log"
    # OUT is the build uid's, whose code (build.rs, proc-macros) is taken as
    # hostile: run this only once every process of that uid is gone (its
    # container exited), with OUT's parent directory this uid's own. OUT is first copied into a directory of this uid's
    # own, regular files with one link alone and never through a symlink, so
    # nothing the build planted can point the upload at this uid's key.
    # Staged beside OUT, on its disk (up to SCCACHE_CACHE_SIZE), not /tmp's.
    stage=$(mktemp -d "$(dirname "$out")/.upload.XXXXXX"); trap 'rm -rf "$stage"' EXIT
    (cd "$out" && find . -type f -links 1 -print0) |
        tar -C "$out" --null --no-recursion -T - -cf - | tar -C "$stage" -xf - --no-same-owner
    # The disk cache keeps an entry at a/b/<key>, S3 at <prefix>/a/b/c/<key>,
    # the same bytes (sccache 0.19's DiskCache and RemoteStorage: recheck on
    # a bump, as a changed layout uploads nothing). Only names of
    # those shapes go up, each logged with its sha256: an object in the
    # bucket that the log lacks means a second writer.
    find "$stage" -type f -printf '%P\n' | while read -r f; do
        case $f in
        sccache/?/?/*) k=${f##*/}; [[ $k =~ ^[0-9a-f]{16,}$ ]] || { echo "skipped $f" >&2; continue; }
            key=sccache/${k:0:1}/${k:1:1}/${k:2:1}/$k ;;
        deps/*.tar.gz) key=$f ;;
        *) echo "skipped $f" >&2; continue ;;
        esac
        grep -q " $key\$" "$log" && continue
        s3 "$key" -T "$stage/$f" -o /dev/null
        echo "$(sha256sum < "$stage/$f" | cut -c1-64) $key" >> "$log"
    done ;;
*) sed -n '24,29p' "$0"; exit 2 ;;
esac
