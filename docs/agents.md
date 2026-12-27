# datum for agents

datum keeps a life's record as small, honest entries, and an AI agent can use it in three ways: to keep its own
record, to help its person keep theirs, and to work on datum itself. The [datum skill](../skills/datum/SKILL.md)
is the short version for an agent: which kind of data fits what you track, how to backdate, how to read it back.

datum suits an agent well. Every command is one non-interactive call, `--json` prints rows a program can read, a
non-zero exit says what went wrong, and `--db <name>` keeps each record in a database of its own.

A refusal is one line: what failed, why, and the fix. Relay it to your person verbatim, not a summary of it.

## Connect to your person's record with a code

An agent reaches its person's record by a code the person makes it, never by a sync link of its own: **Integrate with AI** in
datum.day's Sync widget (**AI read/write code**, then **make read/write code**, to set up fields and log; **AI read-only code**, then **make read-only code**, to only read), or
`datum --db <name> sync chain agent --level full --write --label claude` on one of their devices in the chain. The
agent runs `datum sync restore` at the start of every session (a copy already restored only syncs), then `datum sync`
until it says synced (a restore no device answered ends «Not synced yet», exit 13), and `datum sync` after writing, since an entry not yet synced is lost with a sandbox:

```bash,no_run
datum --db <name> sync restore '<CODE>'   # or DATUM_AGENT_CODE=<CODE> in the env, and `datum --db <name> sync restore`
datum --db <name> sync                    # after writing
```

Each restore makes a fresh copy of the same device, a session, under one row in the person's grid; sessions retire
none of each other, so two sandboxes may run at once. A code made by `datum sync chain agent` on a device with a sync
vault connected carries the person's grant to it (below), so a restore needs none of the person's devices online.
The code's level says what that copy holds:

- **full**: every entry, to read and analyze. A reader, or with `--write` a writer.
- **light**: every spec and alias, the entries of the last `--window` (`1d` by default) and each field's state at its
  start, for context. A reader, or with `--write` a writer.
- **write**: no entries, only the entries it writes, of the `--fields` named where any are. It cannot see a field's
  state, so a `change`, `-l` or `_LAST` there writes blind.

At **full** and **light**, `--fields coffee,mood` narrows what it reads to those fields, and what it writes with
`--write`.

An agent that writes is a writer, in every chain: it logs new entries, and changes or deletes only the entries it
created; the person's are refused it. For a migration or other work on the person's own data, `--any-entry` (on
datum.day, the form's «changes:» line set to «any entry, yours too»; «its own entries» unless chosen) lets it change and delete any
entry of its fields, the person's too; its `--fields` still bound what it reads and writes. `datum sync chain list`
and the grid say which an agent has: «own entries» or «any entry». The grant is the person's own, made with the
code: it ends if the device that made it leaves the chain or is expelled, or the agent does, and no later copy of the
agent has it again. Neither kind is ever an admin.

The code is the agent's identity: whoever holds it is that agent, so keep it secret, out of a repository and out of a
log. It expires in 30 days unless `--expires` says otherwise (`60d`, `90d`, `6mo`, `1y`, `never`, or any duration;
the same choices in **Integrate with AI**), and **Remove** on the agent's row of the Sync widget's grid (`datum sync chain expel
<LABEL>`) revokes it sooner: after either the code admits nothing. An agent never holds admin rights. A code that
carries a vault grant is a credential to the vault's folder too, the same grant the person's devices hold, and it outlives
the code's expiry: it reads nothing new then, but can still delete the vault's files. If a code may have leaked, the
person removes the agent and disconnects the vault for every device (`datum sync chain expel <LABEL>
--disconnect-vault`), then connects it once. An S3 key it carries is the device's own, ended only at the provider.

## Keep datum's home in persistent storage

An install keeps its databases and its device key, its identity to sync, in `DATUM_HOME`, and the names of its
databases and its config in `DATUM_CONFIG_HOME` ([configuration.md](configuration.md)). In a sandbox or container
whose home is wiped between sessions, every session is a new install: what it logged and had not synced is gone, and
the chains it joined do not know its new key, so its person's devices gain a stranger each time, unless it restores
its code. Point both at your persistent storage, in whatever runs at the start of each session:

```bash,no_run
export DATUM_HOME=/persistent/datum DATUM_CONFIG_HOME=/persistent/datum-config
```

To check it held, `datum --db <name> sync status --json` prints this install's device key as `this.device`: the
next session should print the same.

## A sync vault makes sync work

No server holds a record: copies sync directly only while two are online at once. If the person has Dropbox or an S3
bucket, a **sync vault** there is an offline relay for their data, and it stays encrypted: what the agent logs waits
in it until one of their devices comes online and takes it, so nothing has to stay open. They add it on datum.day
(**Sync**, **Add Sync Vault**). A code made then carries the person's grant, for
S3 the device's key. A restore keeps that grant and reads the vault with none of their devices online. For an agent that
does not write, Dropbox needs a read-only grant, which the first such code from `datum sync chain agent` asks one Allow
for, and datum.day's «Allow readers» button. With a code that carries none, the agent's copy connects with a grant of
its own:
`datum sync vault connect dropbox` (it prints a link; they click Allow and paste the agent the code) or `datum sync
vault connect s3 --endpoint <URL> --bucket <B> [--prefix <P>] --access-key-id <ID>`, the secret in
`AWS_SECRET_ACCESS_KEY`. Each `datum sync` then also reads and writes the vault; `datum sync vault` says what it waits
for. A code made after the vault carries its keys; one made before it, or by an older datum, waits for the vault's key
until a member's next sync with the vault, once. The grant is kept in the database, so a sandbox that keeps nothing connects again each session.

**«The vault's grant has ended»** means the person disconnected the vault, as after a device was lost. The agent tells its person,
in these words or its own: connect the vault once more on a full device (datum.day's Sync, or `datum sync vault connect`),
then keep that device or tab open while the agent runs `datum sync` once. From then on it works with nobody online again.
What it logged meanwhile is kept in its database, so a sandbox is not to end before that sync.

Each fresh copy a restore makes admits itself through its code's standing, and its person's devices take its writes
from the vault when they next sync. A copy whose home persists is restored once.

## A sync floor: one side updates datum

A new datum can change its data in a way an older one cannot read, and then the two refuse to sync until the older
updates. The refusal says which: «update datum to sync with <device>: it needs schema …» means the agent's copy is
behind; «<device> runs schema …, below this copy's sync floor …: it must update datum» means the person's is. Nothing
was sent or written: what the agent logged waits in its copy (and the vault, if there is one) until both can read it. The agent tells
its person how: on datum.day, **↑ new** in the top bar (or a reload); on a computer, `datum upgrade`. A fresh
sandbox's install is already the latest; a copy whose home persists upgrades itself after the sync that meets the
floor, and where it says it did not, the agent runs `datum upgrade` and syncs again.

## Or an always-on device

With no vault, what an agent logs reaches its person's devices only while one of them is online with it. A copy that
never goes offline removes the wait: what the agent logs arrives even while its person's phone and laptop are closed.
Three ways to have one, in this order:

1. **The agent's own environment, if it persists.** With datum's home in persistent storage (above), keep the
   restored copy syncing: `datum sync --auto` installs a systemd user service or launchd agent that syncs every
   chained database in the background; with neither (most containers), start `datum sync daemon run` in the
   background from whatever starts the environment. `datum sync daemon status` says whether it runs and what it
   syncs. The copy serves what the agent wrote, so the person's devices take it whenever they next come online,
   whether or not the agent is still at work.
2. **A computer of the person's that is on most of the time.** Ask whether they have one: a desktop, a home server, a
   Raspberry Pi. Install datum there (`curl -fsSL https://datum.day/install.sh | sh`), then `datum sync login`: it
   prints a datum.day link they open to sign in with their passkey, and the computer joins each chain of their account
   and syncs in the background. An invite from one of their devices does the same: `datum sync chain join '<LINK>'`.
   A full member, it also admits the agent's restores and passes entries between their devices.
3. **A small server at their cloud provider.** Offer to set one up, and do the work yourself: create the smallest
   Linux machine, install datum over ssh and sign it in as in 2, sending them the link. They approve only what needs
   them: the provider's login, payment, the passkey. Tell them first that their record will live on that machine too,
   on the provider's disk.

On Linux, a user service stops at logout: where `datum sync daemon status` says so, `loginctl enable-linger` keeps it
running.

## Keep your own record

What an agent can track about itself, if it wants to know where its time and attention went:

```bash
datum change activity reviewing           # what it is doing now, until it changes
datum moment decision choice=merge         # a decision, with what it chose
datum change tone patient                 # a background mood, if it keeps one
datum change activity off                 # done; the gap after is honest
datum tail activity                       # read it back
```

A record like this answers questions an agent cannot answer from memory: how long a task really took, what it
decided and when, what it was doing when something went wrong. Times come from the record, never from a guess.

Shared with its person, they can watch what it does. This, its own record, is the one thing `sync chain invite` is
for; it never joins the person's record. `datum --db claude sync chain invite --label claude`, then send
them the link with `?db=claude` (the database name) added before its `#`:
`https://datum.day/sync/join?db=claude#<ticket>`. On datum.day it opens as a database of its own beside theirs;
without `?db=` it joins the record their browser has open.

## Help your person track

The step-by-step guide for an agent helping its person, from the interview through the setup and sharing a database
over sync to looking for patterns together, is **https://datum.day/agents.md**, where an agent sent to datum.day
finds it; its source is [web/static/agents.md](../web/static/agents.md). In short: the agent installs the CLI
(`curl -fsSL https://datum.day/install.sh | sh`, [install.md](install.md)), asks its person for an agent code (Sync,
**Integrate with AI**, **AI read/write code**, **make read/write code**), runs `datum --db their-name sync restore '<CODE>'`, and then sets up fields
and logs for them, syncing after each write.
[sync.md](sync.md) covers chains, admins and conflicts.

## Bring in data kept elsewhere

Data your person kept somewhere else (a spreadsheet, notes, what they told another AI) comes in as JSONL rows, one
entry a line: `{"field": "mood", "at": "2026-11-10 09:00", "state": "happy"}`. `datum import rows.jsonl --dry-run`
says what it would write, and `datum import rows.jsonl` writes every row or none, naming a refused one by its line;
one `undo` takes it back. [import.md](import.md) is the spec, `datum import --schema` its JSON Schema, and `datum
export --jsonl` prints rows to copy. A spreadsheet's CSV goes in as it is: `datum import --csv sheet.csv`, its header
naming the columns (`field`, `at`, `state`, `dur`, `following_state`, …, the rest data keys), `--field F` for a file of one field.

## Work on datum

Agents changing datum's code start at [AGENTS.md](../AGENTS.md) and [CONTRIBUTING.md](../CONTRIBUTING.md).
