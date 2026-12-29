# Sync

Copies of a database sync peer to peer over [iroh](https://iroh.computer),
as members of a sync chain. Join one with a one-time invite, then sync:

```bash,no_run
datum sync chain invite            # on the first copy: starts a chain, prints `datum sync chain join <LINK>`
datum sync chain join <LINK>       # on the second: it joins the chain, and they sync
datum sync                         # sync with every member once
datum sync status                  # how this copy stands with each member
datum sync chain list              # list them; `datum sync chain expel <WHO>` removes one
```

A chain with no admin is open: any member may invite, expel or rename
another. `datum sync admin add <KEYFILE>` (or a datum.day passkey) locks
it, and from then on those acts take the admin key; removing the last
admin takes `--allow-unlock`, and opens it again. The link is a datum.day
join link (`https://datum.day/sync/join#<ticket>`): opened in a browser, it
joins that browser's copy instead, and with `?db=<name>` (the database name)
before its `#`, `https://datum.day/sync/join?db=<name>#<ticket>`, it joins as
the database of that name, beside the browser's own record: an agent shares
its own record this way (`?db=claude`), so its person can watch it. Only
members are served, and the first command after a member is added warns
about it once. Every
change to an entry is an op signed by this copy's endpoint key (which is
also its iroh identity), and two copies that hold the same ops hold the
same entries. `datum sync help` lists the whole tree.

A member writes and relays: it serves every op it holds. An invite with
`--reader` makes a reader, served the record and writing nothing; one with
`--writer` makes a writer, which writes entries as a member does and, like a
reader, serves only its own ops, so only a member ever relays. A writer
changes only the entries it created and writes no alias or other entry about
the database; filtered to fields (`--fields a,b` or `--kit <KIT>`), it writes
only those and their specs, and with `--fields ''` it is sent the chain's
records alone, for a sensor or an agent that only logs. An invite `--for
@bob` makes another person's reader, with a grant of their own to the sync
vault, which ends alone when you expel their last device. `datum sync chain
role <WHO> member|reader|writer` changes a member's role. The change stands to
what the copy making it holds of that member's writes: those keep the role and
fields they were written under, and every later one takes the new, whatever
date it carries, so a device cannot escape a change by dating its writes
before it. Its chain records too: an ask to upgrade or a grant dated before
the change is judged by the new role.

A reader's or writer's filter may also hold a window: `--window 1d` passes
the entries of the last day, back to the hour, and for each field the entry
that set its state at the window's start, so a field that last changed a
week ago still reads as what it is. `--specs` passes every spec and alias
whatever else the filter says, and neither is windowed. The window is judged
again at every sync: an entry that aged out is dropped from the filtered
copy, unless it holds an op of the copy's own.

An agent with no persistent storage comes back from a code. `datum sync
chain agent --level full|light|write` (datum.day's «Integrate with AI») makes a new
device key and a standing admission for it, an admin act in a locked chain,
and prints `datum-agent:…`, which holds that key and a member to dial.
`datum sync restore <CODE>` in a fresh home makes it this install's device
key and admits a new endpoint by it, at the level's role and filter: full a
reader (a writer with `--write`), light a reader of the last `--window` and
every spec and alias (a writer with `--write`), write a writer sent no
entries, limited to `--fields` where named. At full and light, `--fields`
narrows what it reads to those fields, and a `--write` to writing them. Each restore is a fresh copy of
the same device, one row of the grid, and the endpoints it held before are
revoked as it is admitted; what they wrote stands. Anyone with the code is
that agent until it expires, in 30 days unless `--expires` says (`60d`,
`90d`, `6mo`, `1y`, `never`, any duration), or it is removed (`datum sync
chain expel <LABEL>`, «Remove» on its row), after which it admits nothing.
An agent is never an admin, and one that writes is a writer in every chain,
open or locked: it changes and deletes only the entries it created, which every
copy's fold holds it to, and no `role` makes it a member. `--any-entry`, the
person's grant on the agent's own standing admission, lets it change any entry
of its fields, theirs too, for a migration; its fields stay its bound. Which
field an edit is in is read from the entry as the agent saw it, by what its
edit says it had seen, so a known limit stands: where a member moves an entry
out of the agent's fields, an edit of it the agent signs as not having seen the
move lands, and one that sets the field, dated after the move, puts the entry
back. An agent that truly had not seen the move yet signs the same edit, so no
copy can tell the two apart. It takes an any-entry grant, and any member's move
out of the agent's fields, made at any time, since the agent may say it had not
seen it. The grant
ends where the device that made it, or the agent, leaves or is expelled, and no
re-admission brings it back. `chain list` and `grid` say «own entries» or «any
entry». A create it signs as having seen nothing, as one from a datum before
October 2026 was, is one entry with every entry that held its time and had not
seen it, not only the one there now.

A device you have lost, or that someone else may hold, should be unjoined
(`datum sync chain expel <WHO> --unjoin`, the Sync widget's «Unjoin»), which
sets aside everything it wrote, not only removed. Removing it keeps what the
removing copy held of its writes and refuses every later one, whatever date it
carries; but a member that has not heard of the removal yet still takes them,
until it does.

On datum.day a person can sign in to sync with a passkey (the Sync widget's
«Sign in with a passkey»), where the browser and passkey give WebAuthn's PRF:
passkeys in iCloud Keychain (iOS and iPadOS 18.4, macOS 15.4 and later) and
Google Password Manager do, and Windows Hello's stay on the one device. The
passkey's PRF secret, asked with the fixed salt `datum.day account v1`, is the
same on every device the passkey is on, and an account key is derived from it
(HKDF-SHA256, info `datum account key v1`). A chain started while signed in
has that key as its admin, so it is locked and the account's, and the passkey
itself as an admin passkey, so one passkey signs in and approves; on a chain with no
admin, «Use login key as admin» asks that passkey once and adds the account key
and, where this device learned its public key, the passkey, and makes none.
Signed in, the logo's database menu says whose each database is: your
account's, local, or shared in another chain. «make one your account's» does
the same for a local database or one in a chain with no admin, and `new
database` has a toggle, on by default, that makes the new one your account's
as it is created. Your account's databases are what a device signing in to the
account finds and joins: before it joins any, it asks this device's name,
offering the one it was given or its browser and platform («Firefox on
Android»), and joins as the name given. Opening a join link offers the same
name; emptied, the chain makes one up from what the device runs on.
The CLI takes the account key alone, `datum sync admin add '{"account":"ed25519:<hex>"}'`,
only where it is the account signed in there (`DATUM_ACCOUNT`, else `datum sync login`'s): another
account's is refused while `DATUM_ACCOUNT` names one, and one it cannot prove would lock an open chain
under a key no one may hold, so it asks first on a terminal and off one takes `--allow-unproven`. A sign-in passkey
made before datum.day did both is offered once to be replaced by one that
does both, which each chain of the account takes, the older one approving. No device keeps that key: it keeps a second key, which
reads the account's record and signs nothing, and a browser keeps it until
you sign out, so a reload stays signed in, so each invite, expel and rename in the account's chain asks for the
passkey again, naming what it approves and in which chain. A stolen device
that is signed in is no admin. A device signed in to the same account joins that chain
with no invite from another device: it signs an invite with the account key
and redeems it itself, and a member that lacks the invite writes it as the
admin's before it admits the device. Like any join, it waits until a member is
online. Without PRF, invites are the way in.

Which chains to join, a device signed in learns from the account's record:
a small record published under the account key to two pkarr relays, datum's
own and n0's, so either being down loses nothing, which
anyone can fetch and only the account's devices can read, since it is
encrypted with a second key derived from the passkey's secret. It lists each
chain the account is an admin of, the database it is in and a member or a few
to reach it through. Signing in reads it and joins each chain this device is
not in, into a database of the same name (or `<name>-2` where that one holds
data of its own); a device publishes it again with its own chains whenever
the passkey is asked: at a sign-in, and at each approval, a chain's start
among them. It holds about ten chains, and beside it, for each chain, its
devices with their names and whether it has a sync vault, so a device
signing in shows them before any of them is online: «OAuth Login» where the
vault is in Dropbox, and that it waits for your other devices to sync. datum's relay keeps it for a year
after it was signed and n0's for 7 days, and sending it again does not extend
that: only signing it again does. So two days before it lapses the Sync widget
of a signed-in tab says when, with a button that asks your passkey once and
signs it again.
Once it has lapsed, the widget says so wherever a chain on this device is
your account's, and the same button publishes it again, as does the next
sign-in or approval on any device of the account. A terminal's `datum sync
login` signs it again too, and `datum sync status` on a signed-in terminal
says when it lapses. A sync daemon whose `DATUM_ACCOUNT` holds the passkey's
secret (its PRF output) signs it again daily; one signed in by `login` keeps
nothing that signs, so the passkey renews it.

A terminal signs in by `datum sync login`: it prints a datum.day link, and
opens it where it can. Open it on this computer or on a phone, sign in with
the passkey there, and the page sends the account to the waiting CLI over
the sync relays, sealed to this install's device key, so a CLI on a server
signs in from a phone's browser. On a terminal it asks first for this
device's name and your username, as `chain join` does, Enter keeping the
host's name (`--label` and `--user` give them, and a script is asked
nothing). The CLI joins the account's chains as a browser does, under that
name, and keeps in `account` in its data directory, readable by its
user alone, what reads the account's record and nothing that signs: an admin
act there prints a link for the passkey to approve. `datum sync status` says
which account it is signed in to, and `datum sync logout` forgets it. Only
open a login link from a `datum sync login` you ran yourself: whoever
printed it joins the account's chains.

A device signed in by a datum before `datum 3.2.2899-beta` (as `datum
--version` prints it) kept the passkey's PRF output, which signs for the
account. A newer datum rewrites the `account` file to the form that signs
nothing as it first reads it, but the old bytes can outlive the file in freed
disk blocks, snapshots and backups, and a `DATUM_ACCOUNT` set to it in a shell
profile or script still signs: take it out. The PRF output is the same for
the life of the passkey, so if such a device is lost or stolen, in each chain
the account is an admin of add a new passkey as admin (the Sync widget's «Add
passkey» on datum.day, which runs `datum sync admin add <PASSKEY-JSON>`), then
remove the old account key, the admin labelled `account`: `datum sync admin
remove account`. That drops every device the old passkey signed in and those they
invited, and names them first: invite each one you keep again from a device that
stays. A device signed in only by 3.2.2899-beta or later holds
nothing that signs.

Per key the op with the later hybrid logical clock wins. Concurrent edits
of one key, or a delete against a concurrent edit, leave the entry's
`conflicts` naming each side — the same on every copy that holds both — which
`datum check` and `datum conflicts` show until an edit that saw both settles
it (`datum conflicts resolve`).

An entry brought in by `datum db restore --merge` (or `rename --merge`) where
another holds its place lands under the entry it went under on the copy that
restored it, on every copy in any order, because its op names everything that
copy held and every copy applies it after those. As with any op, that holds
only while the op is honest about what it names. A writer brings no entry in
this way: every copy refuses it.

`datum sync check` reads this copy's rows against its ops, and says what waits
on sync: notices not yet acknowledged, a member's newer schema, changes no
other device has after a day. `datum check` checks this copy alone, and reads
none of it. `datum sync check --fix` deletes an entry whose ops have no row,
and `datum sync refold` writes again a row that is not what its ops fold to.

A copy of the file at another path mints its own key the first time it
signs, so `cp a.db b.db` gives two copies that sync. Two copies found
signing with one key are refused by name; `datum sync chain rekey` gives one of
them a new key (and it joins the chain again). Where the two signed different
changes at the same place, every copy that holds both refuses the old key from
there on, whichever it got first: run `rekey` on each, and each signs again,
with its new key, what it made since.

A copy a newer datum migrated while the rest of its chain stayed behind is
brought back by the chain's datum with `datum sync chain reenter`: it keeps
the file whole beside it, refetches the chain under the same key, and replays
what it made that the chain never had. A change the older datum cannot hold
is named and stays in that backup.
