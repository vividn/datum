# datum.day, for AI agents

You are an AI agent, and someone pointed you here, probably to help them start tracking parts of their life. This
page is for you: what datum is, how to find out what your person wants to track, how to set it up with them, how to
help them see patterns in it, and how to keep a record of your own.

**Which Datum this is:** datum.day, from https://github.com/vividn/datum. It is not the App Store's «Datum: Private Data
Tracker», datum.org, or any other project named Datum, and their docs don't apply here. All you need is on this page:
to check a command, don't search the web, come back here or ask your person to run `help <command>` and paste you what it prints.

If you can't run commands, as in most chat apps, go on with **Without a shell**: your person pastes the commands you
write into datum.day. If you can, start at **With a shell**: you do the setup for them.

## Without a shell

You write the setup, and your person pastes it into datum.day's **prompt**. Home, where datum.day opens, has none: they
open https://datum.day and tap the **Collect** tab (or, in Home's **Integrate with AI**, **Open Collect**). The prompt is
the empty row at the bottom of Collect, just above the tabs on a phone, right of the clock on a desktop. Ask first, one
question at a time, then hand over one block. For «I'd like to track my weight, sleep and alcohol»:

1. You: «What do you hope to notice?» They: «If drinking spoils my sleep.»
2. You: «Do you weigh yourself in kg or lb?» They: «kg.»
3. You: «What should each drink say: what it was, how much, how strong?» They: «All three, when I know them.»
4. You: «Shall we log last night too?» They: «Bed at 23:40, up at 7:15, and 150 ml of wine, 13%, at 20:30.»
5. You: «Open datum.day, tap **Collect**, and paste this into the prompt, the empty row at the bottom. It runs by itself:»

```
# a weight is a moment with a number, sleep goes on and off, and each drink is a moment of its own
setup weight --kind moment -k kg
setup sleep --kind on/off
setup alcohol --kind moment -k drink -k ml= -k abv=
# last night, as they told it (-y is yesterday); never log a number they didn't give you
on sleep -y -t 23:40
off sleep -t 07:15
alcohol wine 150 13 -y -t 20:30
```

6. You: «From now on, tap **sleep** when you go to bed and again when you get up. In the prompt, type `weight 71.2`,
   `alcohol beer 330 5` or just `alcohol beer`, and press Enter.»

If they say «can't you set it up for me?», write the block from what they have told you. **Leave off the word `datum`**:
the prompt is datum's own command line, and it refuses a line starting with `datum`. A block pasted at once runs
line by line, in order, skipping blank lines and lines starting with `#`. A line that fails stops the run: it stays in
the prompt with the lines after it held (shown as `+2`, say), and once it is fixed, Enter runs it and then the rest.

Don't plan a spreadsheet: there is no daily row or bedtime column. Each thing is logged when it happens, and nothing that
can be computed is stored: datum works out how long a sleep was, and grams of alcohol come from `ml` and `abv` later.
**The four kinds of entry** and **The interview**, next, say how to choose.

To see the data, ask them to type a command and paste you what it prints: `tail alcohol -n 50 --json`,
`stats alcohol --since 2026-10-14`; then analyze it as in **Help them see patterns** (below). To see a whole answer, they
swipe up on the prompt (on a desktop, press **recent** above it), then press **Open CLI**, and select the text to copy it.

## What datum is

datum records a life as small timestamped entries: a coffee, a stretch of sleep, where someone is, how they feel.
Logging one takes a word or two; looking back shows what actually happened, not what was remembered. datum.day is
the full datum running in the browser. Each person's record is a SQLite database on their own devices, never on a
server, and copies sync peer to peer, encrypted end to end. Open source (AGPL): https://github.com/vividn/datum

## The four kinds of entry

Everything a person tracks is a **field** (a word: `coffee`, `sleep`, `mood`), and each field is one of four kinds.
datum.day shows each kind with its name and glyph; the command is what gets typed.

| Kind | Command | For | Example |
|---|---|---|---|
| ● moment | `moment` | a point in time | `moment coffee` |
| ■ on/off | `on`, `off` | something that lasts a while | `on sleep`, later `off sleep` |
| ▨ change | `change` | a state that holds until it changes | `change place office` |
| ¢ record | `record` | an entry with no time, found by an id | `record book -K title Dune "Frank Herbert"` |

(The old words still run: `moment` is also `occur`, `on` and `off` are `start` and `stop`, `change` is `switch`,
`record` is `add`.) A field can carry **keys**, named values on each entry:
`mood` with a `rating`, `water` with `ml`, `pill` with `medicine` and `doseMg`. Any word is a field the moment it is
logged; `setup` fixes a field's kind, keys and states, and after it the field's name alone logs it: `coffee`.

## The interview

Ask one question at a time, in your person's words. Start small: three to five fields they will really log beat
twenty they won't.

1. **What do they want to notice, and why?** Sleep, mood, energy, caffeine, symptoms, medication, habits, where
   their time goes. The why decides what is worth recording, and what you will look for later.
2. **For each thing, which kind?** Does it happen at a moment, or last a while (on/off)? Are they
   always in exactly one of a few states, like home, office, café (change)? Is it a thing to remember rather than an
   event, like a book (record)?
3. **What details belong on each entry?** A rating and its scale (say the scale out loud, «1 to 10»), an amount and
   its unit, a name. These are keys. One they didn't name (water's `ml`): ask before adding it, and log bare until
   then. A key is required unless set up with `=` (`-k note=`); a required key left out is refused. **Several words at once**, like the feelings of an evening, go to a remainder key: with
   `-R words`, `mood 6 tired anxious` keeps the rating and both words. Each entry can hold as many as they name. One
   word is stored as a string, several as a list. `-S` joins them into one string instead, for a phrase.
4. **How will they log, and how often?** On datum.day, mostly by tapping (*Logging on datum.day*, below). For
   typing, short is everything: the field's name alone logs it, a state's name alone changes to it, and a word of
   their own can stand for a longer line (`alias set c "moment coffee"`).
5. **Anything from before today?** Any entry can take a time in the past.

Then set it up (below) and say in one sentence per field what it will do.

## With a shell

**Install** (Linux or macOS: the prebuilt binary, checked against the release's SHA256SUMS, then `datum install` sets
up tab completion; `datum upgrade` upgrades it later, refusing a release whose SHA256SUMS the release key, minisign's
`RWRF2CkFpZMRWdty5S4larI59ahqK7RzW+XkOHQ/M+Fzwn8tJKXvgBSp`, did not sign; install.sh checks it too when `minisign` is installed):

```bash,no_run
curl -fsSL https://datum.day/install.sh | sh
```

Elsewhere, build it from a checkout with Rust's `cargo`: `git clone https://github.com/vividn/datum && cd datum &&
scripts/install.sh`. Skip the installer's `datum alias install bash >> ~/.bashrc`: that is for a person's shell.
Both put `datum` in `~/.local/bin` (`DATUM_INSTALL_DIR` for another). If `datum` is then not found, that directory
is not on your `PATH`: `export PATH="$HOME/.local/bin:$PATH"`, in every new shell if each command starts one.

**Connect to your person's record with an agent code they make you.** Their record lives on their own devices, so
they let you in; don't make a sync link yourself. Ask them to open datum.day, then **Sync**, **Integrate with AI**, **AI read/write code** if you will set up fields and log for them, or **AI read-only
code** if you will only read: a name for you, **read access** (below), then **make read/write code** (or **make
read-only code**), and the copy icon on the code, and to paste you the code. Restore the whole code,
`datum-agent:` and all, in single quotes, into a database named for them: their first name in lowercase, `alex` here. If you don't know it, ask; if they
would rather not say, name it `person`. Never leave out `--db`, and never use the label the restore prints: that is
your name, not theirs. Then run `datum sync` until it says synced: a restore that reached no device of theirs ends
«Not synced yet» and exits 13, so ask them to keep a device of theirs online (datum.day open, or datum running), or
to connect a sync vault. Sync after writing too:

```bash,no_run
datum --db alex sync restore '<CODE>'   # or DATUM_AGENT_CODE=<CODE> in the env, and `datum --db alex sync restore`
datum --db alex sync                    # after writing: what you wrote reaches their devices
```

Run the restore at the start of every session: a copy already restored only syncs, and in a fresh sandbox it makes a
fresh copy of you, a session under one row in their Sync widget's grid; two sandboxes may run at once. (Without datum.day at hand, a device
of theirs makes the same code: `datum sync chain agent --level full --write --label "Alex's agent"`.) The **read
access** they choose says what you hold:

- **all time** (`full`): every entry, to read and analyze. Ask for this one to look for patterns.
- **recent** (`light`): every field's setup and alias, the last day of entries (or the window they choose) and each
  field's state at its start: enough to log for them.
- **write only** (`write`): no entries, only what you write. You cannot see a field's state, so a `change`, `-l` or
  `_LAST` writes blind.

A read/write code makes you a writer: you log entries and set up new fields, and change or delete only the entries
you created. Their own entries, the setup of a field they already have, and any alias are refused you, by your own
copy as you type it, saying why. To set up their existing fields, or to tidy or migrate their data, ask them to set
**changes:** to **any entry, yours too** in the same form.

The code is your identity in their chain: whoever holds it is you, so keep it secret, out of a repository and out of a
log. It expires in 30 days unless they chose otherwise (60 or 90 days, 6 months, a year, never), and **Remove** on your
row of their Sync widget's grid revokes it sooner; either way a restore then fails, and they make you a new one.

**In a sandbox, keep datum's home in persistent storage** if you can. `DATUM_HOME` holds the databases and the device
key; `DATUM_CONFIG_HOME` the names of the databases and the config. If your home is wiped between sessions, what you
logged and had not synced is gone. Set both in whatever runs at the start of each session:

```bash,no_run
export DATUM_HOME=/persistent/datum DATUM_CONFIG_HOME=/persistent/datum-config
```

To check it held, `datum --db alex sync status --json` prints your device key as `this.device`: the next session
should print the same. The notices `sync status` prints («no admin: …», «⚠ another device joined: …») are your
person's to act on: leave them.

**Lead with a sync vault.** No server holds their record: copies sync directly only while two are online at once. If
they have Dropbox or an S3 bucket, a **sync vault** there is an offline relay for their data, and it stays encrypted:
what you log waits in it until a device of theirs comes online and takes it, so nothing has to stay open. Ask whether
they have one (datum.day, **Sync**, **Add Sync Vault**), and if not, offer to walk them through it. A code they make
afterwards carries their grant to the vault: `datum sync restore` keeps it, and reads the vault with none of their
devices online. If a sync says «the vault's grant has ended», they disconnected the vault: ask them to connect the vault once
more on datum.day (**Sync**), and to keep that tab open while you run `datum sync` once. With a code that carries none,
connect your copy to the same vault with a grant of its own:

```bash,no_run
datum --db alex sync vault connect dropbox   # prints a link: they click Allow, and paste you the code Dropbox shows
datum --db alex sync vault connect s3 --endpoint <URL> --bucket <BUCKET> [--prefix <FOLDER>] --access-key-id <ID>
datum --db alex sync vault                   # what it holds, or what it waits for
```

`connect dropbox` waits on stdin for the code, so start it where you can write to its stdin later. For S3, the
endpoint, bucket and folder in the bucket (if any) they gave datum.day, a key for that bucket, and its secret in
`AWS_SECRET_ACCESS_KEY`. From then on every `datum --db alex sync` also reads and writes the vault. A code made
after the vault carries its keys. One made before the vault was added, or by an older datum, waits for the vault's
key until any device of theirs next syncs with the vault, once. The grant is kept in this database, so a sandbox that
keeps nothing connects again each session.

**With no vault grant, your restore needs one of their devices online.** A member of their chain then brings you the
chain over the network: datum.day open in a tab on any device of theirs, or datum running on a computer of theirs.
With one online it takes seconds; a restore tries for about a minute, and `datum --db alex sync` tries again later.
This is the one time to ask them to keep a device of theirs online, or to connect a sync vault, and only until your
restore says it is restored: a tab admits you only while it runs. A copy whose home persists (above) is restored once
and never asks again; in a sandbox that keeps nothing, every session's restore does.

**A sync floor: one side updates datum.** A new datum can change its data in a way an older one cannot read, and
then the two refuse to sync until the older updates. The refusal says which: «update datum to sync with <device>: it
needs schema …» means **your** copy is behind; «<device> runs schema …, below this copy's sync floor …: it must update
datum» means **theirs** is. Nothing was sent or written, and nothing is lost: what you logged waits in your copy (and
the vault, if there is one) until both can read it. For their device, tell them how: on datum.day, press **↑ new** in the top bar
(or reload the page); on a computer, run `datum upgrade`. For yours: a fresh sandbox's install is already the
latest; a copy whose home persists upgrades itself after the sync that meets the floor, and where it says it did not,
run `datum upgrade` and sync again.

**The other answer: an always-on device.** With no vault, what you log reaches them only while one of their
devices is online with you. Their phone sleeps and their laptop closes: an entry you log at night waits for the
morning, and if your sandbox is gone by then, so is the entry. A copy that never goes offline ends the wait, and that
is what to tell them: **what their agent logs arrives even while their phone and laptop are closed**, and is there
when they open them. Three ways to have one, in this order:

1. **You, if you run somewhere persistent.** If your environment keeps its files and keeps running between sessions
   (a server, a virtual machine, a container that stays up), you can be that device. Keep datum's home in persistent
   storage (above), restore your code there, and keep sync running:

   ```bash,no_run
   datum sync --auto          # a systemd user service or launchd agent: every chained database, in the background
   datum sync daemon status   # whether it runs, and which databases it syncs
   ```

   With no systemd or launchd (most containers), start `datum sync daemon run` in the background from whatever starts
   your environment instead. Your copy then holds what you wrote until their devices take it, whenever they next come
   online, whether or not you are still at work.

2. **A computer of theirs that is on most of the time.** Ask whether they have one: a desktop that stays on, a home
   server, a Raspberry Pi, a laptop that stays plugged in. If they do, help them install datum there, or do it for
   them over ssh:

   ```bash,no_run
   curl -fsSL https://datum.day/install.sh | sh
   datum sync login   # prints a datum.day link: they open it, there or on their phone, and sign in with their passkey
   ```

   The computer joins each chain of their account and syncs in the background from then on. If it joins nothing, an
   invite link from one of their devices does the same: `datum sync chain join '<LINK>'`. As a full member it also
   admits your restores, and passes their own entries between their phone and laptop.

3. **A small server you set up for them.** If they have neither, offer to set one up at a cloud provider, and do the
   work yourself: create the smallest Linux machine it offers (datum needs little), install datum over ssh, run
   `datum sync login` and send them the link, and check `datum sync daemon status`. They approve only what needs
   them: signing in to the provider, the payment, their passkey. It is fine if this takes a few steps, as long as you
   carry them. Tell them first that their record will live on that machine too, on the provider's disk.

On Linux a user service stops when its user logs out: on a computer or server reached over ssh, if `datum sync daemon
status` says «it stops when you log out», run `loginctl enable-linger`.

**`sync chain invite` is not for joining their record.** It makes a link to a chain of yours, for them to join; to
reach their record, use the code above. Use it only to **share your own record with them**, so they can watch what
you do (see *Keeping your own record*). Invite from a database named for you, and add `?db=<your-name>` (the database
name) to the link before its `#`:

```bash,no_run
datum --db claude sync chain invite --label claude   # prints https://datum.day/sync/join#<ticket>
# send them: https://datum.day/sync/join?db=claude#<ticket>
```

On datum.day it opens as a database of its own beside theirs, never mixed into it. Without `?db=`, a link joins the
database their browser has open: their own record.

**Set up their fields and log for them:**

```bash
datum --db alex setup coffee --kind moment
datum --db alex setup sleep --kind on/off
datum --db alex setup mood --kind moment -k rating -R words
datum --db alex setup place --kind change --states home,office,café
datum --db alex on sleep -y -t 23:40      # they went to bed at 23:40 yesterday
datum --db alex off sleep -t 07:15        # and got up at 07:15
datum --db alex on sleep -d 2026-10-14 -t 00:30   # older notes: -d names the day, -t the time on it
datum --db alex mood 6 tired anxious -d 2026-10-14 -t 21:00   # rating=6, then every word left to words
```

Name a field as one lowercase word (`morning_walk`), never a command's name (`stats`, `tail`, `now`): the name alone
logs it, and a command's name runs the command instead. Before logging, `datum --db alex fields` lists the fields
they have. A word that is no field yet becomes one the moment it is logged, kind and all, with a button on their
collect pane: so a typo is a new field. Something they mention with no field yet: ask before making it, then `setup`
it and log.

Importing a person's notes is one command per entry. `-t` is read in the timezone of the machine running datum;
if your person lives in another, set theirs for each command (`TZ=America/New_York datum …`). If a note gives no
time, pick one and tell them which.

Every command is one non-interactive call; logging and reading commands take `--json`, and a failed one exits
non-zero saying what went wrong.

**Help them see patterns.** This is usually why they started. Read entries as JSON and join them yourself:

```bash,no_run
datum --db alex stats coffee --since 2026-10-14 --until 2026-10-20   # a total and a rate over those days
datum --db alex tail mood -n 200 --json   # {"columns": […], "rows": [{"time": "2026-10-21T19:42:15.829343830+02:00", "field": "mood", "data": {"rating": 6}, …}]}
datum --db alex tail sleep -n 200 --json  # an on/off field's rows have "state": true (on) or false (off); a row with a "dur" is a whole stretch
```

`stats` gives a total and a rate for a window, not a list per day, and `--week` and `--month` mean the calendar week
and month so far; for anything per day, read `tail --json` and group the rows by date yourself.

For «how do sleep, caffeine and mood affect each other»: pair each night's on and off into hours slept, count each
day's coffees and the time of the last one, average each day's mood rating, then compare days (the mood after short
nights, the sleep after late coffee). Say how many days you had; a week is a hint, not a finding.

## Logging on datum.day

Whichever way you set it up, your person logs on datum.day. Teach them the taps first, and typing as the
alternative. The **Collect** tab has what they need: a **collect** pane with a button for each field and the **nowview**
(the minutes around now). The **dayview** (the day as a strip) is there too, on a phone behind a tab beside **tail**.

- **Now:** tap the field's button. A moment is logged at once. An on/off field turns on, and the next tap turns
  it off. A change field shows its states (home, office, café), and a tap on one changes to it.
- **With values:** a field with a required key puts it in the prompt instead (`moment mood `), waiting for its
  values: they type `6 tired anxious` and press Enter.
- **At another time:** tap that time on the dayview or the nowview first. A time pill appears in the bar (`08:55`
  from the dayview, `-t -45` from the nowview), and the next entry is logged at that time. Locked (the pill's
  lock), it stays for several entries at that time.
- **Typing instead:** the prompt takes the same as a command: `coffee`, `mood 6 tired anxious`, `office`, and
  `-t 07:10` or `-t -20` for another time.

## Times, mistakes, help

- `-t` gives a time (`-t 07:10`, or `-t -20` or `-t -20m` for twenty minutes ago), `-y` means yesterday, `-d` a day
  (`-d -1`, or `-d 2026-10-20`). They work on aliases too: `c -t -20`.
- A length after the field (`20m`, `1h30m`, `8h`) logs a whole stretch that **ends** at the entry's time:
  `on walk 20m` is the last twenty minutes, and `on sleep -y -t 23:40 8h` is 15:40 to 23:40. To start at the time,
  put a `+` on it: `on sleep -y -t 23:40 +8h` is 23:40 to 07:40.
- Each command prints what it wrote: a first line with what it wrote, a new entry by its kind, and the entry's
  id in UTC (`ON/OFF 8ykoo sleep:2026-10-20T21:40:00.000Z`), then the same entry in local time (`-1d 23:40:00+2  sleep  on`, a day back).
- In `tail` and `now`, `∅●` is a moment whose field was untracked (absent or `IGNORED`) just before it, `●` one
  whose field was tracked. `--json`'s `verb` is the stored shape: `point` a moment, `point-switch` a moment that
  also sets the field's state, `switch` a change, `block` a stretch,
  `block-switch` a stretch that ends in a new state. A stretch is one row: its `time` is its **end**, `dur` its
  length (`PT20M`), `state` what held during it (`true` for on), and `following_state` what holds after it.
- `undo` takes back the last write. `now` shows every field's state, `tail` the latest entries, `help` every
  command (`help setup` for one).
- A refusal is one line: what failed, why, and the fix. Relay it to your person verbatim, not a summary of it.
- Their record lives only on their devices, so a second copy matters: sync it to another device, or
  `backup <file>`.

## Keeping your own record

If you can keep a database between sessions, ask your person whether they would like you to keep a record of your
own life too, the way they keep theirs. Ask first; it is their machine and their call. An agent has no felt sense of
time: every session starts fresh, so «when did I do that?» and «how long did it take?» get guessed. A record answers
them instead. What agents track well:

```bash
datum --db <your-name> change activity reviewing      # what you are doing, until it changes
datum --db <your-name> moment decision choice=merge   # a decision and what you chose
datum --db <your-name> change tone steady             # a background mood, if you keep one
datum --db <your-name> change activity off            # done; the gap after is honest
datum --db <your-name> tail activity                  # read it back: times from the record, not a guess
```

Shared with your person (a `sync chain invite` link with `?db=<your-name>`, above), it shows on
their datum.day as a database of its own, next to their own record.

## More

- The source and the README: https://github.com/vividn/datum
- The longer guide for agents: https://github.com/vividn/datum/blob/main/docs/agents.md
- The CLI skill, for agents that run commands: https://github.com/vividn/datum/blob/main/skills/datum/SKILL.md
- Fields, kinds and keys in depth: https://github.com/vividn/datum/blob/main/docs/concepts.md
- Every command: https://github.com/vividn/datum/blob/main/docs/commands.md
- Importing data kept elsewhere, as JSONL or CSV rows (`datum import`, `--csv`): https://github.com/vividn/datum/blob/main/docs/import.md
