#!/usr/bin/env python3
"""Name guard (da-r6o39): no word listed in NAME_GUARD reaches a PR.

usage: name-guard.py BASE [PR_JSON]

NAME_GUARD (env) holds one entry a line, a Python regex searched for
case-insensitively, so a plain word matches as a substring and `\bword\b` as a
whole word only. An entry that does not compile fails the run. It is searched
for in: every line the PR adds (`git diff BASE...HEAD`, a removed line is allowed)
and the path it is in, the message, author and committer of every commit in
BASE..HEAD, and the `title` and `body` of PR_JSON, the forge's PR object. It
prints no match, line, file, sha or entry's number, only the kind of place, once
however often it is hit: a PR's author reads the log, and could otherwise learn
the entries by guessing, a guess a line, a file or a commit. An empty or unset
NAME_GUARD fails, as a guard with nothing to look for examined nothing.

The outcome is also posted as the status `ci/name-guard` at the PR's head
(RED_STATUSES, RED_TARGET and TOKEN in the env), so the cannery can notice
somebody trying words (da_pf0r4cc9). It matches the sentences below: change them
there too. A failed post only warns.
"""
import json
import os
import re
import subprocess
import sys
import urllib.request

CLEAN = "no guarded word was found"
FOUND = "a guarded word was found"
BROKEN = "the word list has a fault"


def git(*args):
    return subprocess.run(["git", *args], check=True, stdout=subprocess.PIPE).stdout.decode("utf-8", "replace")


def post(outcome):
    try:
        body = {"state": "success" if outcome == CLEAN else "failure", "context": "ci/name-guard",
                "description": outcome, "target_url": os.environ["RED_TARGET"]}
        urllib.request.urlopen(urllib.request.Request(
            os.environ["RED_STATUSES"], data=json.dumps(body).encode(), method="POST",
            headers={"Authorization": f"token {os.environ['TOKEN']}", "Content-Type": "application/json"}), timeout=20).close()
    except Exception as e:  # whatever it is, the verdict stands
        print(f"::warning::could not post ci/name-guard ({type(e).__name__})")


def main(argv, guard):
    entries = []
    for e in filter(None, map(str.strip, guard.splitlines())):
        try:
            entries.append(re.compile(e, re.IGNORECASE))
        except re.error:
            print("::error::NAME_GUARD holds an entry that is not a valid regex")
            return BROKEN
    if not entries:
        print("::error::NAME_GUARD secret missing")
        return BROKEN
    print(f"name guard: read {len(entries)} entries")
    found = set()

    def check(text, where):
        if any(e.search(text) for e in entries):
            found.add(where)

    base = argv[1]
    header = True
    for row in git("-c", "core.quotePath=false", "diff", "-U0", "--text", "--no-color", "--no-ext-diff",
                   "--no-renames", f"{base}...HEAD").split("\n"):
        if row.startswith("diff --git "):
            header = True
        elif header and row.startswith("+++ "):
            check(row[6:] if row.startswith("+++ b/") else row[4:], "the path of an added file")
        elif row.startswith("@@"):
            header = False
        elif row.startswith("+"):
            check(row[1:], "a line of the diff")

    log = git("log", "--format=%an <%ae>%x00%cn <%ce>%x00%B%x1e", f"{base}..HEAD")
    for commit in filter(str.strip, log.split("\x1e")):
        author, committer, message = commit.strip("\n").split("\x00", 2)
        for text, what in ((message, "message"), (author, "author"), (committer, "committer")):
            check(text, f"a commit {what}")

    if len(argv) > 2:
        with open(argv[2], encoding="utf-8") as f:
            pr = json.load(f)
        for key in ("title", "body"):
            check(pr.get(key) or "", f"the PR {key}")

    for where in sorted(found):  # the order found would tell which came first
        print(where)
    if found:
        print("::error::name guard: each kind of place above holds a NAME_GUARD entry; if you can't find it, ask a maintainer")
        return FOUND
    print("name guard: no entry found")
    return CLEAN


if __name__ == "__main__":
    outcome = main(sys.argv, os.environ.get("NAME_GUARD", ""))
    post(outcome)
    sys.exit(outcome != CLEAN)
