#!/usr/bin/env python3
"""A new or changed dependency holds a PR for vividn (da-jks33).

usage: lockfile-check.py BASE HEAD
       lockfile-check.py --npm-query BASE HEAD
       lockfile-check.py --lane BASE HEAD ADVISORY_DB NPM_ADVISORIES

Reads Cargo.lock and web/pnpm-lock.yaml at both revisions through git, so
nothing of the PR runs. Prints one line for each third-party package HEAD adds
or changes: another version, or at one version another source, checksum or
resolution (a lockfile pointed at another tarball). A package only removed
prints nothing, nor does a workspace crate, which has no source. Exits 1, after
its lines, when Cargo.lock gains a `git` source, and at once when a lockfile
holds no package this reads: a new format must not read as all of them removed.

--lane (da-ftorw; vividn, 2026-11-19: «Yes advisory-driven patch bumps can skip
my click») prints the same lines, each in the lane followed by the advisory that
put it there, and exits 0 only when there are lines and every one is: one old
version of one name to a patch bump of it, both X.Y.Z alone (a pre-release or
build is out of the lane), from the same registry, crates.io's for Cargo.lock (a
line from another prints its source, da-uar51), which an advisory names affected
at the old version and patched at the new. ADVISORY_DB is a checkout of RustSec's
advisory-db, NPM_ADVISORIES the npm registry's bulk advisory answer to what
--npm-query prints. A line out of the lane exits 2, anything unread 1.

A patch bump no advisory names is in the lane as a companion (da-qv5so; vividn,
2026-11-30) when the new lock entry of a line an advisory names depends on it, as
url 2.5.9, RUSTSEC-2026-0592's fix, requires form_urlencoded 1.2.3: Cargo.lock's
`dependencies` (one naming a source, a companion from that source alone), pnpm's
`snapshots:`. A companion's line names the line that put it
in; companions alone are no lane.
"""
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

# Cargo.lock's lane is crates.io's alone (da-uar51): RustSec is asked by name
CRATES_IO = ("registry+https://github.com/rust-lang/crates.io-index", "sparse+https://index.crates.io/")


def show(rev, path):
    done = subprocess.run(["git", "show", f"{rev}:{path}"], capture_output=True, text=True)
    return done.stdout if done.returncode == 0 else ""


def cargo(text):
    return {
        (p["name"], p["version"], p["source"], p.get("checksum", ""))
        for p in tomllib.loads(text).get("package", [])
        if "source" in p
    }


def pnpm(text):
    """The `packages:` section, read by its indentation: PyYAML is no dependency of CI's."""
    found, key, inside = {}, None, False
    for line in text.splitlines():
        if line and not line[0].isspace():
            inside = line.rstrip() == "packages:"
        elif inside and (m := re.match(r"  (\S.*?):( .*)?$", line)):
            key = m[1].strip("'\"")
            found[key] = ""
        elif inside and key and (m := re.match(r"    resolution: (.*)$", line)):
            found[key] = m[1]
    rows = set()
    for key, resolution in found.items():
        at = key.index("@", 1)  # a scope's own @ is first, a peer's or a URL's later
        name, version = key[:at], key[at + 1 :]
        rows.add((name, version, resolution))
    return rows


def cargo_needs(text):
    """Each crates.io entry's dependencies as listed: `name`, `name@version`, or `name@version (source)`."""
    needs = {}
    for p in tomllib.loads(text).get("package", []):
        if p.get("source") in CRATES_IO:
            needs[f"{p['name']}@{p['version']}"] = {re.sub(r" (?!\()", "@", d, count=1) for d in p.get("dependencies", [])}
    return needs


def pnpm_needs(text):
    """Each snapshot's dependencies, `name@version`, its peers dropped, read by `snapshots:`'s indentation."""
    needs, key, inside, deps = {}, None, False, False
    for line in text.splitlines():
        if line and not line[0].isspace():
            inside = line.rstrip() == "snapshots:"
        elif inside and (m := re.match(r"  (\S.*?):( .*)?$", line)):
            key = m[1].strip("'\"").split("(")[0]
            needs.setdefault(key, set())
        elif inside and (m := re.match(r"    (\S+):", line)):
            deps = m[1] in ("dependencies", "optionalDependencies")
        elif inside and deps and key and (m := re.match(r"      (\S.*?): (\S+)$", line)):
            needs[key].add(f"{m[1].strip(chr(39) + chr(34))}@{m[2].split('(')[0]}")
    return needs


def named(old, new, label):
    """Each package HEAD adds or changes: its line, its row, and its name's rows gone."""
    gone, came = old - new, new - old
    for row in sorted(came):
        name, version = row[:2]
        rows = [g for g in sorted(gone) if g[0] == name]
        was = sorted({g[1] for g in rows})
        if version in was:
            yield f"{label}: {name} {version} changed its source or checksum", row, rows
        elif was:
            yield f"{label}: {name} {', '.join(was)} -> {version}", row, rows
        else:
            yield f"{label}: {name} {version} added", row, rows


def read(parse, rev, path):
    text = show(rev, path)
    rows = parse(text)
    if text and not rows:
        sys.exit(f"::error::{path} at {rev} holds no package this reads")
    return rows


def lockfiles(base, head):
    for path, parse in (("Cargo.lock", cargo), ("web/pnpm-lock.yaml", pnpm)):
        yield path, read(parse, base, path), read(parse, head, path)


def version(text, partial=False):
    """A version as a key: X.Y.Z, a pre-release just below it. Partial pads, and says how much it held."""
    m = re.fullmatch(r"(\d+)(?:\.(\d+))?(?:\.(\d+))?(-[0-9A-Za-z.-]+)?", text)
    held = [int(p) for p in m.groups()[:3] if p is not None] if m else []
    if not m or len(held) < 3 and (not partial or m[4]):
        raise ValueError(f"a version this does not read: {text!r}")
    key = (*held, *[0] * (3 - len(held)), 0 if m[4] else 1)
    return (key, len(held)) if partial else key


def comparator(text, bare):
    """One bound of a range, `bare` the operator of one with none."""
    m = re.fullmatch(r"(>=|<=|>|<|=|\^|~)?(.+)", text)
    op, (v, held) = m[1] or bare, version(m[2], partial=True)
    if op == "<":
        return lambda x: x < v
    if op == ">=":
        return lambda x: x >= v
    if op in ("<=", ">", "=") and held == 3:
        return {"<=": lambda x: x <= v, ">": lambda x: x > v, "=": lambda x: x == v}[op]
    if op not in "^~" or v[3] == 0:
        raise ValueError(f"a range this does not read: {text!r}")
    # below the next ^ the first figure held that is not 0, or the last; ~ the minor
    i = min(1, held - 1) if op == "~" else next((i for i, p in enumerate(v[:held]) if p), held - 1)
    top = (*v[:i], v[i] + 1, *[0] * (2 - i), 0)
    return lambda x: v <= x < top


def within(at, text, bare):
    """Whether version `at` is in a range: npm's `||` of spaced sets, or one of cargo's, commas between."""
    for one in text.split("||"):
        one = re.sub(r"(\S+)\s+-\s+(\S+)", r">=\1 <=\2", one)
        one = re.sub(r"(>=|<=|>|<|=|\^|~)\s+", r"\1", one)
        bounds = [comparator(b, bare) for b in re.split(r"[\s,]+", one) if b not in ("", "*")]
        if all(b(at) for b in bounds):
            return True
    return False


def rustsec(db, name, old, new):
    """The RustSec advisory naming `old` affected and `new` patched."""
    for path in sorted(Path(db, "crates", name).glob("RUSTSEC-*.md")):
        front = tomllib.loads(re.match(r"```toml\n(.*?)\n```\n", path.read_text(), re.S)[1])
        advisory, versions = front["advisory"]["id"], front["versions"]
        patched = versions.get("patched", [])
        spared = patched + versions.get("unaffected", [])
        if front["advisory"].get("withdrawn"):
            continue
        if not any(within(old, r, "^") for r in spared) and any(within(new, r, "^") for r in patched):
            return f"{advisory} https://rustsec.org/advisories/{advisory}.html"
    return None


def npm(answer, name, old, new):
    """The npm registry's advisory naming `old` affected and `new` not."""
    for advisory in answer.get(name, []):
        if within(old, advisory["vulnerable_versions"], "=") and not within(new, advisory["vulnerable_versions"], "="):
            return f"{advisory['url'].rsplit('/', 1)[-1]} {advisory['url']}"
    return None


NEEDS = {"Cargo.lock": cargo_needs, "web/pnpm-lock.yaml": pnpm_needs}

REGISTRY = {
    "Cargo.lock": lambda was, row: was[2] == row[2] and row[2] in CRATES_IO,
    "web/pnpm-lock.yaml": lambda was, row: all(re.fullmatch(r"\{integrity: [^,{}]+\}", r[2]) for r in (was, row)),
}


def bump(path, row, rows):
    """The old version when `row` is a patch bump of the one version of its name gone, from the same registry."""
    if len(rows) != 1 or not REGISTRY[path](rows[0], row):
        return None
    if not re.fullmatch(r"\d+\.\d+\.\d+", rows[0][1]) or not re.fullmatch(r"\d+\.\d+\.\d+", row[1]):
        return None
    old, new = version(rows[0][1]), version(row[1])
    return rows[0][1] if old[:2] == new[:2] and old[2] < new[2] else None


def npm_query(base, head):
    query = {}
    for path, old, new in lockfiles(base, head):
        for _, row, rows in named(old, new, path):
            if path != "Cargo.lock" and (was := bump(path, row, rows)):
                query.setdefault(row[0], []).append(was)
    print(json.dumps(query))
    return 0


def lane(base, head, db, answer):
    answer, found = json.loads(Path(answer).read_text()), []
    for path, old, new in lockfiles(base, head):
        for line, row, rows in named(old, new, path):
            was, why = bump(path, row, rows), None
            if was:
                look = rustsec if path == "Cargo.lock" else npm
                why = look(db if path == "Cargo.lock" else answer, row[0], version(was), version(row[1]))
            found.append((path, line, row, rows, was, why))
    fixes = [(path, row, why) for path, _, row, _, _, why in found if why]
    needs = {path: NEEDS[path](show(head, path)) for path in {f[0] for f in fixes}}
    whys = []
    for path, line, row, rows, was, why in found:
        if was and not why:  # a companion: an advisory-named line's new entry depends on it
            why = next(
                (f"companion of {r[0]} ({w.split()[0]})" for p, r, w in fixes
                 if p == path and {row[0], f"{row[0]}@{row[1]}", f"{row[0]}@{row[1]} ({row[2]})"}
                 & needs[p].get(f"{r[0]}@{r[1]}", set())),
                None,
            )
        elsewhere = path == "Cargo.lock" and sorted({r[2] for r in (row, *rows)} - set(CRATES_IO))
        print(f"{line}: {why}" if why else f"{line} (held: from {', '.join(elsewhere)}, not crates.io)" if elsewhere else line)
        whys.append(why)
    return 0 if fixes and all(whys) else 2  # no line, or companions alone, puts nothing in the lane


def main(base, head):
    git = []
    for path, old, new in lockfiles(base, head):
        for line, _, _ in named(old, new, path):
            print(line)
        if path == "Cargo.lock":
            git = sorted(f"{r[0]} {r[1]} from {r[2]}" for r in new - old if r[2].startswith("git+"))
    for line in git:
        print(f"::error::Cargo.lock gains a git source: {line}", file=sys.stderr)
    return 1 if git else 0


if __name__ == "__main__":
    if sys.argv[1] == "--npm-query":
        sys.exit(npm_query(*sys.argv[2:4]))
    if sys.argv[1] == "--lane":
        try:
            sys.exit(lane(*sys.argv[2:6]))
        except Exception as e:  # an advisory or an answer unread holds, saying why
            sys.exit(f"::error::advisories unread, so this holds for vividn: {e!r}")
    sys.exit(main(sys.argv[1], sys.argv[2]))
