#!/usr/bin/env python3
"""The PR's one fail-before comment (da_flrfm50p), written by
.forgejo/workflows/fail-before.yml's `comment` job from the reports
scripts/fail-before.sh's two halves hand out of its `report` job: created once,
then edited at each head.

    fail-before-comment.py   (env: HEAD_SHA, BASE_SHA, RUST_SAYS, WEB_SAYS,
                              UNNAMED, NUMBER, REPO, SERVER, TOKEN)

A half with no report says so; the job's result can't say why, as each of its
steps continues on error. UNNAMED is the web
selection's (testmap.mjs select), the changed files no web test names, a line
each, and closes the comment (da_g6wye27f).
"""
import json
import os
import urllib.request

MARK = "<!-- fail-before -->"
HALVES = {"RUST": "Rust tests", "WEB": "Web test files"}


def call(method, url, body=None):
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request(url, data=data, method=method, headers={
        "Authorization": "token " + os.environ["TOKEN"], "Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=60) as r:
        text = r.read()
    return json.loads(text) if text else None


def comments(listing):
    """Every comment, page by page: a page stops at its default size. A page
    that brings nothing new ends it, should the forge not page this list."""
    seen, page = {}, 1
    while True:
        got = call("GET", f"{listing}?limit=50&page={page}") or []
        new = [c for c in got if c["id"] not in seen]
        seen.update((c["id"], c) for c in new)
        if len(got) < 50 or not new:
            return sorted(seen.values(), key=lambda c: c["id"])
        page += 1


def render(env):
    out = [MARK]
    for half, title in HALVES.items():
        says = env.get(f"{half}_SAYS", "").strip()
        if not says:
            says = "no report (its setup failed, or it was cut short: see the `report` job's log)."
        out.append(f"**{title}**: {says}\n")
    if lines := env.get("UNNAMED", "").splitlines():
        out.append("**Changed files no web test names**, which this run's web selection left to staging. A "
                   "`Web-Tests: all` commit trailer, or the `web-tests/all` label (no push needed), runs the "
                   "map's tests:\n" + "\n".join(f"- {line}" for line in lines) + "\n")
    out.append(f"Fail-before at {env['HEAD_SHA'][:12]}: the tests this PR adds or changes, run on its "
               f"parent {env['BASE_SHA'][:12]}. One that passes there may not test the change. "
               "A report, never a red (da_flrfm50p).")
    return "\n".join(out)


def main():
    body = render(os.environ)
    print(body)
    repo = f"{os.environ['SERVER'].rstrip('/')}/api/v1/repos/{os.environ['REPO']}/issues"
    listing = f"{repo}/{os.environ['NUMBER']}/comments"
    ours = [c for c in comments(listing) if c["body"].startswith(MARK + "\n")]
    if not ours:
        call("POST", listing, {"body": body})
    elif ours[0]["body"] != body:
        call("PATCH", f"{repo}/comments/{ours[0]['id']}", {"body": body})


if __name__ == "__main__":
    main()
