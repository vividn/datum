# The sync vault: encrypted bundles in storage the person already has

**Status: a design for review, nothing built** (da-1r0ju). ístina reviews the crypto and the keys (§2, §6),
vividn the whole. Each section says what was read in the code and what is proposed; a proposal is marked
**Proposed**, and the questions left for review are listed in [Open questions](#open-questions).

vividn, 2026-12-03: «yeah, let's pursue the sync mailbox idea, with dropbox as a first try», and 2026-12-07: «I
don't want to get to attached to dropbox for the sync vault. In the long run it needs to be able to support other
user friendly cloud providers and bring your own S3 bucket». The store is five calls (§3.6): Dropbox's app folder,
OneDrive's (§3.8), an S3-compatible bucket (§3.7) and a directory each implement them.

## The problem

An agent that runs for a minute in a sandbox must reach its person's datum when none of their devices is online.
Easy Sync is peer to peer: a session needs two copies online at once, so an agent that wakes while every device
sleeps has nobody to sync with. Something must hold the changes in between, and vividn will not host anyone's
readable data. So the changes wait as **ciphertext in storage the person already has**: a sync vault of encrypted sync
bundles in their Dropbox's app folder, their own S3 bucket, or another store. The store is pluggable, so a relay vividn may run later is a second store on
the same format, and the careful thinking is done once.

A sync vault is not a backup and not a copy of the database: it holds signed ops, encrypted, and nothing reads them
but a member of the chain.

## What was read

In the code, for this design:

- `crates/datum-core/src/db/sync.rs`: the op (endpoint, gapless seq, HLC, `deps`, `effect`, `sig`), the fold, the
  version vector (`sync_vector`), ops that wait on a gap (`waiting_ops`), filtered readers and their `caught_up`
  marks, purge stubs, and `SHARED_KEY`, the refusal of two copies signing with one key.
- `crates/datum-core/src/db/sync/chain.rs`: every chain record kind, the fold of membership, admin signatures and
  batches, and the sealing that exists: `seal_grant` / `open_grant` (X25519 of the Ed25519 keys through SHA-256,
  AES-256-GCM), `seal_login`, `seal_where` (a key from the chain id alone, a random nonce).
- `crates/datum-core/src/db/sync/chain/standing.rs`: the standing admission, `claim` and its `admit` judged at a
  member's clock, `agent_role`, and why a restore takes a fresh endpoint.
- `crates/datum-commands/src/commands/sync_agent.rs` and `crates/datum-sync/src/lib.rs` (`agent_code`, `Agent`):
  what an agent's code holds (the device secret, the chain, the ticket's addresses, label, role, fields, expiry),
  and `restore`, which today needs a member online to admit the copy.
- `crates/datum-core/src/db/sync/account.rs`: the account record, the precedent for ciphertext on a third party's
  store (AES-256-GCM under `seal` on n0's pkarr relay), and the in-house `hkdf32`.
- `crates/datum-core/src/db/sync/ops_io.rs`: `db ops export` / `import`, ops as signed lines with their envelopes.
- `crates/datum-sync-wire/src/lib.rs`: the `Store` trait (`vector`, `ops_since(peer, since, limit)`, `apply`), and
  `ROUND`, 8,192 ops.
- `web/src/lib/s3.ts` and `web/src/lib/backups.ts`: datum.day's precedent for a third-party store, whose transport
  is TypeScript and whose backups are «NOT ENCRYPTED in v1»; the CLI on wasm has no network.
- `docs/agents.md` and `docs/sync.md`: agent codes and restore as a person and an agent meet them.
- vremya's notes of the talk with vividn (cantownhall, `notes/agent-mailbox-2026-12-03.md`): options A, B, C′ and C.

Dropbox's documentation, read on 2026-12-03 (§3.2 says what each page said and what it did not), and a spike run
with vividn on a development app, `datum-dev`, on 2026-12-04 (§3.2's «Tested»; vremya's notes, cantownhall,
`notes/sync-vault-build-plan-2026-12-04.md`, «Spike results» onward, every response quoted with its tokens hidden).

---

## 1. Bundles

### 1.1 The folder

**Proposed.** Paths are relative to the app folder's root, one folder per chain, so one connection never mixes two
chains and a chain's folder goes whole when the chain dissolves. Every name but a bundle's own is hidden behind
`N(x)`, the first 16 bytes, as hex, of HMAC-SHA-256 under the chain's **names key**: 32 random bytes made with the
first connection and carried by the chain to every holder (§1.6), so a holder of a grant finds the folder and nobody else
learns a chain id, an endpoint or an audience from a name:

```text
/N(chain id)/
  keys/<record digest>.json            the chain's vault_key records, copied out (§2.2), so a copy can read before it holds the chain
  N(audience)/N(endpoint)/<ulid>.dmb   bundles: the audience `all`, or a filtered reader's, writer's or agent's own (§2.1), each under the endpoint that wrote it
  snap/N(audience)/<ulid>.dmb          compacted snapshots (§1.5)
/doors/<D(device key)>.json            an agent's door: the names key's record, sealed to its device (§1.7), or to a writer's endpoint (§1.8)
/doors/<A(admin key)>/<epoch>.json     an account's door: the names key and an `all` epoch, sealed to an admin key (§1.8)
```

Every copy writes only under its own endpoint and never overwrites a bundle: an upload uses Dropbox's `add` mode with
a name no other copy makes, a ULID, so writers never contend.

### 1.2 What a bundle holds

**Proposed.** A bundle is a file of two parts:

1. A header, one line of JSON in the clear: `{"v": 1, "chain": N(chain id), "audience": N(audience), "epoch": <key
   id>, "by": N(endpoint), "name": <ulid>, "eph": <the bundle's ephemeral public key, hex>}`. It says which key opens the body and
   nothing about what the body holds; inside, the body names the chain, audience and writer in the clear. A `v`
   other than 1 is a newer datum's format: a pull keeps that bundle unread and reads it again once another build
   runs the copy, and never refuses it for good (da-mc16v).
2. The body: AES-256-GCM (§2.6) of a gzip of JSON lines, the header as associated data. Its first line is
   `{"covers": {<endpoint>: [<from seq>, <to seq>], …}, "made": <hlc>, "schema": N, "floor": F, "datum": <build>}`,
   a hint for reading and never believed (§1.3), and the rest are ops exactly as `sync pipe ops` and `db ops export` print them, envelope and signature
   whole. A filtered audience's bundle holds the lines a filtered reader is sent today: an entry's ops on one line,
   `{"remove": hid}`, and a `caught_up` mark.
   `schema` and `floor` are what the writer says in a session's handshake, and a pull holds a bundle across a sync
   floor as a session does (da_t3jtoxki): it takes the chain's records alone (`Db::sync_hold_records`) and keeps
   the bundle, said in the session's words. Below the writer's floor, it is read again once another build runs the
   copy, as a `v` it does not know; past the writer's schema, once a bundle of that writer's says it is past the
   floor too (`Db::vault_lift`). So a copy whose last bundle in a folder said an older schema than it runs puts one
   of no ops there when it has nothing else to send (`_meta` `vault_said`, da_6q8u78hp): its upgrade alone lifts
   the wait, which names the writer it waits on. A first line saying no schema is a build's from before, schema 76 at least.

**Anyone may encrypt to an audience** (§2.1), so a bundle that opens says nothing of who made it. Only what is signed
is believed: an op by its endpoint's signature, as always. A line that is no op (a `purged` or `skipped` line naming
seqs a purge order took, a `caught_up` mark, a `remove`) is believed only when the bundle carries it signed by its
writer's endpoint and that endpoint is a live full member's, the copy a session with that member would have heard
it from. A `purged` or `dormant` line naming the writer's own ops alone is the writer speaking for itself, and is
believed from any live member, a writer's too, which relays nothing else (da-f7fib). Unsigned, or another's, it is
dropped: a forged `purged` line would otherwise fill a gap with nothing and lose the op for good. A line that may read
otherwise later (its writer not a member yet, a `purged` run this copy cannot fill yet) keeps its bundle to be read
again, but only once the chain has a record more, or the copy holds more seqs of the run's endpoint: no one outside
the membership can move either, so a word signed by any key costs each copy one read, not one a pull.

A bundle carries chain records as well as entry ops, so a copy that only ever meets the vault still learns every
admission, revoke and key.

### 1.3 Push, pull, and the two cursors

**Proposed.** A vault is a peer that is never online, so a copy keeps for it what a session would ask of a peer:

- **What it has pulled**: Dropbox's `list_folder` cursor for the chain's folder, the names the folder lists now,
  and the name and **covers** of each bundle it has opened: the seqs of the ops inside it whose signatures verified,
  computed as the bundle is opened (with the seqs a believed `purged` line names), never the bundle's own `covers`
  line, kept in a local table (`vault_seen`, never synced, gone
  with a purge). A pull is
  `list_folder/continue` from the cursor, every new bundle in an audience it reads downloaded and opened, and all
  of their ops applied as one round through the existing apply: records first, then HLC order, and an op whose
  seq has a gap before it waits (`waiting_ops`) until the bundle that fills it is pulled. A `reset` from Dropbox
  (the cursor was dropped) is a fresh `list_folder` and a re-read of the names it lacks in `vault_seen`.
- **What the vault holds**: the union of the covers of the bundles and snapshots **the current listing names**,
  a version vector. A bundle claiming to cover every seq of every endpoint covers only the ops it carries that verify,
  so it cannot make every copy think the vault holds what it lacks (ístina). The covers a copy has opened are only a cache of each name's: a name the listing no longer
  holds (deleted by compaction, by a token holder, or lost) drops its covers, so whatever the copy holds of them it
  pushes again. A push is
  `ops_since(<the audience>, <that vector>, ROUND)`, the same query a session answers, encrypted and uploaded as
  one bundle, and repeated while a round comes back full. A filtered audience's push keeps, beside each bundle
  it puts, the seqs its `caught_up` mark read past (after the mark's `since`, up to its `caught_up`), the ops its
  filter left out too, so its next push starts after them as a session's next round does, and an entry that leaves
  the filter reaches the vault as a `remove` (da_ksqyy7de). Those seqs move that push's vector alone, never what the
  vault is said to hold.

A copy pulls before it pushes, so it sends only what the vault lacks as far as it knows. Two copies pushing at
once may both send a third copy's ops: the apply is idempotent and compaction drops the duplicate (§1.5).
A pull the store fails partway applies the bundles it got before the failure, and the push goes on all the same,
so a copy's own writes reach the vault whatever it could not read; the exchange then fails with the pull's error
(da_rxnf0wkp). A store busy (429) or failing (5xx) is asked three times more, after the wait it asks for or 1, 2
and 4 s.

Who pushes what follows who relays today: a full member pushes everything the vault lacks, its own ops and
every other copy's, while a writer and an agent that writes push only their own (`Role::relays`). A reader, and an
agent that does not write, hold a read-only grant (§3.3) and pull only: a reader's records travel by p2p as today,
and a reading agent's claim reaches the chain when its session first meets a member (it reads the vault with its
device key, admitted or not). Each push goes to every
audience (§2.1) a session would send it to: chain records to all of them, an entry's ops to `all` and to each filtered
audience whose filter passes them, as `ops_since` with that peer passes them. So an agent writing while every device
is offline reaches every other agent that may read what it wrote, filtered or not, as an online member would serve
them (vividn, 2026-12-03: «The mailbox should allow reading to agents just like an online instance»).

An audience a copy writes into without holding its key it cannot read, so it cannot know what another copy put
there. **It counts there only its own bundles**, each kept in `vault_seen` as it is put, with the covers it knew
when it wrote it, so it sends its own ops there once, and again only what the listing shows was removed: a pull
forgets a name only once it is gone from the whole listing, a folder it cannot read included (ístina, on #2385). A
re-send at every push would rewrite a filtered writer's whole history into `all` each time, growing until
compaction. Only a writer that is no full member writes into an audience it cannot read, and it writes only its own
ops.

### 1.4 Sizes

**Proposed.** A bundle holds at most one `ROUND` (8,192 ops) and at most 4 MiB of plaintext, whichever comes first,
far under Dropbox's 150 MiB limit for one `files/upload` call, so no upload session is needed. A first push from a
large history is many bundles, as a first p2p sync is many rounds; compaction (§1.5) folds them into a snapshot. A
copy refuses to download a bundle over 16 MiB, or over 64 MiB of new bundles in one pull in all, and says so
(§6.4): a cap per endpoint would cap nothing, since the endpoint is a path any token holder can forge. A store's
listing gives no size (the `VaultStore` trait), so a bundle is measured once it is got: the 16 MiB refusal keeps it
unread, not undownloaded.

### 1.5 Compaction and expiry

**Proposed.** Bundles pile up, one per push. When a copy that is a full member finds more than 256 bundles, or more
than 64 MiB, in an audience, it compacts that audience:

1. It writes a snapshot, `snap/N(audience)/<ulid>.dmb`: every op it holds that the audience reads,
   `db ops export`'s lines (purge stubs as its `skipped` line), its `covers` the snapshot's vector, under the
   audience's newest key (§2.3).
2. It deletes each bundle whose `covers` the snapshot covers, but only once the bundle is seven days old, so a copy
   that listed it and has not yet downloaded it is not left with a gap. A copy that meets a deleted bundle it had
   not opened reads the newest snapshot instead.
3. It keeps the two newest snapshots of an audience and deletes the older ones.

A snapshot re-encrypts under the newest key, so compaction is also how ciphertext under an old key leaves the folder
(§2.5). It deletes, too, any file whose writer is no live member, whose header names a key no accepted record holds,
that does not open (never one whose header's `v` it does not read: that waits for a newer datum, §1.2), none of whose ops verify, or that holds another endpoint's op though the endpoint its header and
path name relays nothing (a writer, an agent's session): §6.4. A purge order (`wipe`) takes the folder with it: the copy carrying out the order
deletes every bundle and snapshot made before it, and a dissolved chain's folder goes whole.

Nothing in the folder expires by time alone: the ops it holds are the person's data until a snapshot covers them.

### 1.6 How it joins Easy Sync

**Built (da-zi3ix): a side channel shaped like a peer, not a session.** A vault has no handshake and no state-hash verify:
it answers no question and proves nothing. It uses the `Store` side of the wire crate (`vector`, `ops_since`,
`apply`) with the vault standing in for the peer, from a module of its own in `datum-sync`, beside iroh:

- **Native**: bare `datum sync` pulls and pushes it after the p2p sessions, whichever failed. An exchange waiting on
  nothing is a sync: with it, every member offline exits 0, the offline lines kept (da_4b9wpna5). `sync run` and the
  sync daemon do on a thread beside them, at once, then each minute (`DATUM_SYNC_VAULT_EVERY_MS`) and within half a
  second of a write, with no added dependency: HTTP through `curl`, as `datum upgrade` and the account record's
  renewal already do. A pull's apply, and only the apply, takes the `<db>.applying` gate a session's takes, so listing and getting never
  turn a session away as busy. Dropbox's
  `list_folder/longpoll` between ticks is not built: the store's listing offers no change feed (S3 has none), so
  each exchange relists.
- **datum.day**: the page's sync leader does the HTTP to Dropbox or an S3-compatible bucket (`#lib/vaultSync.ts`, the
  bucket signed by `#lib/s3.ts`, so it must allow the page's origin by CORS), at each pull and after a
  write; the CLI on wasm builds, encrypts, opens and applies bundles through hidden commands (`sync vault grant`,
  `sync vault apply`, `sync vault push --stdout`), so the format lives in Rust alone. datum-sync's vault builds
  without its iroh half (its `net` feature) for that.

Each op is judged by its own signer, never by the channel: a session can lean on who its peer is, but a vault has
none, and a bundle's writer is believed for nothing, so the apply judges every op's standing by the endpoint that
signed it, as it does a relayed op (ístina). The next p2p session between two members verifies as today, and a
mismatch is diagnosed as today: the vault moves ops between copies and never touches the fold.

**Built (da-jwhg0): the chain carries the names key.** vividn, 2026-12-07, of how a device joins a vault: «(b)
sounds right», only the names key travels and each device keeps a grant of its own. A chain record, `vault_names
{v, to, eph, sealed, key, store}` (`chain/vault_names.rs`), seals to one holder, as a `vault_key` is sealed
(§2.2), `{"names_key", "store", "salt"}`: one record per holder, to each live full member and each reader, writer
and agent that holds any audience's epoch, a member admitted later and an agent's standing sealed by the next
connect or exchange of a full member that holds it. In the clear it carries two commitments: `key`, SHA-256 of a
tag and the names key (256 random bits, so no salt), and `store`, SHA-256 of a tag, the salt and the store's
identity (ístina, 12-07: «commit to it, seal the value»): Dropbox's `account_id`, an S3 store's endpoint, bucket
and prefix, a directory's path. So a member who is not the account holder (§5) sees neither the account nor the
bucket, and every holder still refuses a store that differs; the salt, since account ids and bucket names are
guessable. The fold refuses a record as a `vault_key`'s (written by no live full member, sealed to no live holder,
a writer saying it saw its own removal) and one whose commitments are not the first's, so the chain has one key
and one store; a move (§5) is not built. A holder that opens a key or a store its record does not commit to
refuses it: one writer cannot hand two holders two keys.

The first record sets the vault's **pin**, its two commitments. In a locked chain setting it is an admin's act, as
other acts are: `sync vault connect` on a full member signs its records with the key file, the account signed in,
or a passkey's approval, and the hidden `keep` with `--admin-key`; until one is signed, every copy waits, saying
so. datum.day's «Add Sync Vault» keeps the grant, then runs the hidden `sync vault pin` as any sync act, so its
passkey approves the pin (da_3jzb5m1x): `keep` alone, its stdin the grant, could not ask, and every copy waited. A vault kept with no pin, refused or connected before, says on its line in Sync what it waits for, and offers «Approve with passkey», the same `pin` (`sync vault --json`'s `waits` and `approve`, da_0p5824qz). A later record sealing the pin set to a holder admitted since is a message, as a key record is (ístina, on
#2426). The pin does not move once set: a copy remembers the pin it first opened (`_meta` `vault_pin`, local), and
refuses, loudly, a chain whose pin differs later, as when a full member's record dated before the first folds
before it. `sync vault disconnect` forgets it, so a person who wants the move connects again.

`sync vault connect` (Dropbox, S3), `keep` (a directory, and datum.day's connect) take the names key from the
chain and make none: on a copy that is no full member, a grant to a store none of the chain's vaults is in is
refused, on screen, in words naming them (another Dropbox account, another bucket); a full member's adds a vault
(below). Where the chain has none yet, a full member's first connect, or first
exchange, makes it and writes its records; any other copy waits for one, and says so, as does a copy the chain has
sealed no key to yet, whatever key it holds: only its seal says the store the pin names. Two members' first
connects at once each write one; the fold takes the earlier, and the copy that opened the other refuses the move,
as above. After connecting, a copy
checks the folder holds its chain's `keys/` records where the chain holds any, and says why when it does not (an
empty folder, or another vault); datum.day, whose connect lists nothing, checks at its first pull. `keep` still
takes a pasted grant, refusing a `names_key` that is not the chain's, and one that is the chain's still waits for
the seal to this copy. The kept grant keeps a copy of the key, written by `keep` and each exchange; the hidden
`grant`, which datum.day's leader reads to reach the store, writes nothing, to the grant or the chain (da-hftu5).

The names key never rotates, and is sealed to every holder, filtered or not: so a name in the folder must encode
nothing a filtered reader may not learn, and today's (the chain, an audience, an endpoint) do not. A future name
that would takes a names key per audience instead (ístina's condition). It is never in the folder, a log, `sync
status --json` or a backup's clear text.

**Built (da_o0iyrnwl): more than one vault.** A chain may keep its ops in several stores at once, say a Dropbox and
a bucket an agent reaches.

- **Each vault its own names key.** A vault is a distinct pair of commitments, a names key and a store, in the order
  the fold took them; the first is the pin, as before. One key a store and one store a key: the fold refuses a
  record whose key is a vault's and whose store is not, or the other way about. So no two folders share a name, and
  what a copy has read of one (`vault_seen`, by name) is never read as the other's; a pull forgets and reads again
  only names under its own folder. The doors (§1.7, §1.8) are each vault's, put in its own folder.
- **Adding one.** `sync vault connect` and `keep` add a grant to a store no vault of the chain is in, kept beside the
  others (`_meta` `vault_more`, after the first's `vault_store`, one grant a vault, named by its store and never by
  the device), and replace only the grant kept to the same store. On a full member this writes the new vault's
  records, its key made fresh, an act as the first pin is: an admin approves it in a locked chain, `sync vault pin`
  running over every grant. Any other copy is refused, naming the chain's vaults, and a copy holding a vault's
  records it cannot open yet waits for that seal rather than add one beside it.
- **Pushes and pulls go to every vault** this copy holds a grant for, one after another: no primary and no mirror,
  each its own cursor. A vault that fails is said on the exchange's line and the others exchange still; the
  exchange fails only when every vault failed.
- **A restore, and a fresh copy, read every vault they reach**, in the order the grants were kept: any one
  answering is enough. Two vaults never disagree: each op is judged by its signer, and what one lacks another's
  bundles bring, so a vault behind is filled at the next push.
- **Removing one** is a copy's: `sync vault disconnect <STORE>` (a bucket, `dropbox`, a path; bare with several
  kept is refused, naming them) ends and forgets that grant alone. The chain's records stay, as records do; a vault
  no copy keeps a grant to is reached by none.
- **One vault alone is as before**: its records, pin, key, folder and grant are unchanged. A build from before
  refuses a second vault's records as a store other than its pin, takes none of it, and goes on with the first; the
  state hash a session verifies reads entries alone, so the two still verify, and no sync floor is raised.
- **Not yet**: datum.day keeps and exchanges the first vault alone, and a device's `describe` says the first
  grant's state; adding another there, and a row a vault in the device list, are a later bead's.

**Built (da_v9x8za8k): datum.day's «Add Sync Vault».** Under the Sync widget's grid, while the page's database keeps
no store, a third button beside «Add device» and «Integrate with AI» opens a modal (`layout/VaultSheet.svelte`) that
offers each store the page reaches, Dropbox and an S3-compatible bucket, and says at each step what is stored where:
the store holds only sealed bundles; this device's grant or key is kept in this browser's copy of the database
(`vault_store`), never synced or sent to another device; each other device connects its own, the chain carrying the
names key, so nothing is pasted. Dropbox leaves for the Allow screen (§3.2), asking for an app key while none is built
in. A bucket takes its endpoint, region (AWS's from its endpoint, else `auto`, as `connect s3` reads it), bucket,
folder and key, shows the CORS rules the page needs, and is kept only once the key lists it; `keep` puts it in the one
form `connect s3` keeps, so both pin the same store, and says, as `connect` does, whether the copy holds the names key
or what it waits for (a chain, a full member, an admin's approval). A vault kept, the row under the grid names it, with
Disconnect, in the button's place.

`sync status` gains one line: the vault, when it was last pulled and pushed, and what it waits on (the account
holder's Allow, a key, a member's admit); `--json` carries it as `vault`. A line for each grant not yet revoked
(§3.5) comes with the grants.

### 1.7 An agent's door: the names key with no member online

**Built (da_3jzb5m1x).** vividn, 2026-12-15, of an agent that had synced once and then waited on every pass for «a
full member to connect the vault»: «shouldn't the oauth flow be enough». The names key reaches a copy only in its
chain, and a `vault_names` record sealed to an agent's standing after its last session reaches it only through the
folder, which it cannot find without that key. Its epoch keys were never the gap: `keys/` holds them sealed to its
device (§2.2), readable once it has the folder's name.

- **What is stored where.** A full member's push puts, beside `keys/`, one **door** per live holder but a full member
  (a standing's device; a reader's or writer's endpoint, as a device its account admitted, §1.8) that a
  `vault_names` record the fold took is sealed to: `doors/<D>.json` at the store's root, outside every chain's
  folder, `D` the first 16 bytes, as hex, of SHA-256 of a tag and the device key. It holds that record's signed op
  line, sealed again to the device key under a label of its own (`{eph, sealed}`), put once and never overwritten.
  `sync chain agent` also seals the names key and every epoch to the new standing as it writes it, so the restore's
  one session carries them.
- **How the agent reads it.** A copy whose chain gives it no names key gets its own device's door, then its
  endpoint's, opens it, and believes it only as a record of its chain sealed to that key, signed by an endpoint it holds as a live full
  member, committing to the chain's key and store where it holds them, and opening to what they commit to; its store
  must be the grant's own. The key reaches the folder for that pull and is not kept: the bundles bring the record,
  and from then on the chain says it. Anyone with the token can put a door, but only a member's signature makes it
  read.
- **What a store reader learns.** How many standings have doors, and, for one who already holds a device key (a
  member, reading the chain), which door is that agent's. Not the chain, the key, a member or an audience: the
  content is sealed.
- **A revoked standing** gets no new door, and keeps the one it had, which opens to the names key it already held:
  that key never rotates (§1.6). What stops it is §2.4: no epoch made after the revoke is sealed to its device, in
  the chain or in `keys/`, and its grant is revoked (§3.5).

Restore itself needs no member online since §4.2: kept before it, the grant reaches the door, which a copy in no chain
yet believes as signed by an endpoint its code names.

### 1.8 A passkey's fresh device: the device list with nothing else online

vividn, 2026-12-16: «You log on with a passkey, and regardless if anyone else is online or not, you should be able to
see the whole member list, see any sync vaults you're connected to (with a very visible, "OAuth Login", if it is
needed (such as for dropbox)). If there are no other members online and no sync vault active: Put a visible waiting
for other devices to be online to sync.»

Before it (da_buol0ko5), a device signed in by passkey learned only the account record (docs/sync.md): per chain its
id, its database and up to three members' endpoint ids, unlabeled. The device list is the chain's records, which reach
a copy only from a member online, and the vault's keys are sealed to endpoints and standings (§1.6, §2.2), never to
the account.

- **Built: the device list on pkarr, paged** (vividn, 2026-12-16: «can we do multi step record search? … with
  possible pagination to get to all the devices», and of one passkey touch: «great, that should be a much nicer user
  experience»). Each chain's devices (live members that are no agent's copy, and agents' standings, never a restore's
  sessions) go in pages, each its own pkarr packet, TXT `_devices`, under a **page key**: HKDF of the PRF output with
  `info` «datum account devices <chain> <n>», sealed under `seal`, about a dozen devices a page with their labels. The
  account record, in its version 2, gives each chain its page count and its vault's store (`dropbox`, `s3`, `local`).
  A page count, not each page's public key: 32 bytes a page would cut the record from about ten chains to about six,
  and a page is read at sign-in, with the PRF output that derives its key in hand; what a device keeps afterwards is
  the list stored on its pending join. Writing needs the PRF too, so a device that keeps `seal`, a stolen one included,
  cannot rewrite the list. Pages are signed with the record (`sync account --record`, `--renew`, the daemon's daily
  renewal, and an exchange that admits its copy by the account, below) and lapse with it. A renewal reads the pages
  the relays hold and keeps each device on them its own chain knows nothing of, so a device's renewal drops none it
  has not heard of, and one the chain holds as gone stays gone (da_q2f4gdiq). A page no relay answers for refuses
  the renewal, the relays' copy left standing. Two renewals that both read before either writes still race: the last
  one's pages stand, and the other device is listed again at its own next renewal. A page past its 1000 bytes spills to the next, up
  to 255; a record past them refuses in words, naming the most chains it holds. They are a display the account signs; the chain's records stay the authority on who is
  a member. A datum before version 2 reads the record as none.
- **At sign-in**, datum.day's and `sync login`, each chain joined fetches its pages from the relays at once and keeps
  their devices and the vault's store on its pending join (hidden `sync account --devices`), still at ONE passkey
  touch. `sync status` and the Sync widget list them until a member admits this copy, with the wait, and where the
  chain has a vault this device holds no grant to, datum.day shows «OAuth Login» (Dropbox: this device's own grant,
  §3.3) or «Connect vault» (S3: a key of its own, §3.4), and the CLI names `sync vault connect`. A grant kept, the
  vault is listed as this device's.
- **Built: reading the vault before a member admits it** (da_ir81dq4s; vremya, 2026-12-17: read only, on vividn's «let's
  focus on the vault functionality first»). A full member's push puts an **account door** for each Ed25519 admin key
  of its chain, the account key of a chain made signed in among them, and each `all` epoch it holds:
  `doors/<A>/<epoch>.json`, `A` the first 16 bytes, as hex, of SHA-256 of a tag and the key, never overwritten. It
  holds the chain's id, the names key, the store's identity and that epoch's secret, signed by the member's endpoint,
  sealed to the admin key (not to `seal`, which a signed-out or expelled device keeps). A device whose chain seals it
  no names key, holding a pending join or a chain no member has admitted it to, opens its account's doors with the
  account key's secret, `DATUM_ACCOUNT`'s PRF output, and believes one only signed by a live full member of the chain
  it holds, or, holding none yet, by a member the account's pages list on its pending join, naming the store its
  grant is to; the bundles then bring the chain. It reads and nothing more: the epochs open bundles and are never a
  copy's to write to (§2.2), and from the chain read until it is admitted (below, or by a member) the copy signs
  nothing, a log refused in words, its pending join cleared or not (da_tqiuofrz: `_meta` `sync_door_chain` remembers
  the chain the door read), so it puts nothing in the vault either. Whoever holds the passkey reads every new epoch
  through the door, since a member puts one for each: removing a device stops only a device without the passkey, and
  only rotating the account key stops the rest. Without the PRF output an exchange waits, saying so.
- **Built: writing before a member admits it** (da_6t1l0ltg; vividn, 2026-12-17: «The passkey alone should be enough
  to join the chain. There shouldn't need to be any more ceremony»). The account key's being an admin is the
  delegation. With the PRF output in hand, any exchange, after its pull and before its push, writes the copy's own
  **account admission**, `admit {endpoint, label, via: "account", sig}`, signed by the account key
  (`chain/account_admit.rs`), and ends the pending join: only where that join is the account's sign-in (it holds the
  vault the pages name), or the copy's own admission was refused, never for a copy whose device holds a standing (an
  agent's), and only where the account key is an admin. One the fold would refuse writes nothing, and the exchange
  goes on, waiting. The record names its chain and endpoint and no class: the fold makes it a writer. The fold takes
  it only in a locked chain, signed by an admin at its place, as the endpoint's own op (judged before it is seen, as a claim is, so another's copy dated first keeps
  it out neither), and for an endpoint the chain never listed: one revoked, purged or departed comes back by a
  member's invite. It admits a **writer of any entry**, unfiltered (ístina, 2026-12-17: ops, never membership): it
  admits, revokes, invites and seals no one, so no agent is ever admitted this way; an agent holds no passkey, and its
  standing stays a member's (§4.1). It pushes to the `all` epoch its fold accepted, as any writer does, and the full
  members seal it the names key and the epochs at their next push, the names key through a door at its endpoint
  (§1.7), so it needs the passkey only until then. Admitted, it signs the account's record and pages again, so a
  device signing in next lists it with no member online (da_q2f4gdiq).
  Revoking a device stops it unless it holds the passkey: an endpoint revoked is never admitted by the account again,
  but the passkey admits a fresh one. Rotating the account stops the rest: a new passkey added as an admin, the old
  one removed. The whole fold then refuses every account admission the old key signed, however it is dated (its
  writer chooses its HLC). Re-keyed past, such a copy reads nothing new through the vault and pauses its pushes
  (§2.3); holding the refusal of its own (from a member's session), it refuses its writes in words, saying to sign in
  again. The new passkey admits it at its next exchange, its doors opening the new epoch whether a names key is held
  or not, as a member's invite does. The removal of an Ed25519 admin key is a removal of a holder of `all` (§2.4): the next full member's push makes a new
  epoch, whose doors are sealed to the admins left, so the old passkey's doors open nothing written after. Older
  builds refuse the admission until they upgrade, holding the device's ops as refused, and take them then: no sync
  floor. Not built yet: datum.day admitting so (it reads through the door, below, and its exchange writes no
  admission), and a device that describes itself before a session.
- **Built: datum.day reads it too** (da_qq995hf3). Native and datum.day resolve the folder by one `channel::reach`:
  the chain's names key, else this device's door, else the account's, the page fetching a door as it fetches a
  bundle (`sync vault apply`'s `want`). The PRF output is held in the tab's memory alone (`heldPrf`, `account.ts`)
  from its sign-in until a sign-out in any tab, and handed to the vault's commands as `DATUM_ACCOUNT`; never stored,
  so a reload drops it, Dropbox's OAuth redirect among them. Where the exchange then waits on the door
  (`sync vault --json`'s `passkey`), the vault's row says so, «Touch your passkey to read the vault: the Dropbox
  page cleared it», and «Read with passkey» asks it once; nothing is asked where no door waits. A failure on the
  page's side (a grant Dropbox ended) is noted by `sync vault failed`, and `sync vault --json` says it as `error`.

---

## 2. Encryption

What exists: ops are signed by their endpoint and never encrypted. The sealing that exists is to one key at a time,
`seal_grant`: an ephemeral Ed25519 key per seal, X25519 of the two keys through SHA-256 to an AES-256-GCM key, a fixed
nonce since the key is fresh. A content key the chain's members share does not exist.

### 2.1 Audiences and epochs

**Proposed.** A content key belongs to an **audience** and an **epoch**:

- the audience `all`: every full member, unfiltered reader and unfiltered writer, every agent with neither fields
  nor a window;
- one audience per filtered reader, writer or agent, keyed by its device key (an agent's standing `device`) or, for
  a person's filtered reader, its endpoint: its bundles hold only what its filter passes, the lines a member's
  session sends it today (`ops_since` with that peer), and the full members hold its key too, to read what it
  writes.

So a filtered agent's key opens its own audience alone: a chain-wide key would hand an agent limited to `coffee` and
`mood` the whole of the person's data, and its filter would mean nothing in the vault.

An **epoch** is a **key pair**: a random Ed25519 secret, used as `seal_grant` uses a device's, whose public half is
in the clear on its records and whose secret only its holders are sealed. Anyone may encrypt to an audience; only
its holders decrypt. That is what lets agent Y, writing in `coffee`, put its entry in filtered agent X's audience
without being able to read the rest of it, as a member's session would send X that entry. Its key id is
`SHA-256("datum vault key id\n" || public key)`, 16 bytes as hex, which a bundle's header names. An audience
holds one epoch until a holder is removed (§2.4).

### 2.2 The key record

**Proposed.** A new chain record kind, `vault_key {v, audience, epoch, public, to, eph, sealed}`: `public` the
epoch's public key, and its secret sealed to one holder's key exactly as `seal_grant` seals a grant (`to` the
recipient, `eph` fresh per record). `v`, 1, says how it is sealed, as a grant's and a login's do; the fold
refuses another, saying to update datum (da-mc16v). One record per
holder per epoch, so adding a holder adds a record and rewrites none. The recipient is:

- a full member's or a person's reader's **endpoint key**, since a removal is of an endpoint, and one install's other
  copies may stay in the chain;
- an agent's **standing device key**, since each restore is a new endpoint (§4.2), and the device is what the
  person admitted and can revoke (`revoke_standing`).

A `vault_key` is written by a live full member and by no reader, writer or agent, and the fold refuses one whose
`to` is no live holder of its audience at the record's place in the fold: a removed endpoint, an expired or revoked
standing's device, a key the chain never admitted, or for a filtered audience anyone but the full members and that
audience's own device. So a member cannot seal an epoch to an outsider through the chain; it can still hand the key
out by other means, as it can hand out the data it reads. It is a member's message, as a `grant` is, unsigned by an admin even in a locked chain, since replacing a key cannot wait for a passkey. It is a
chain record, so it syncs as one by both channels, and a copy also writes it to `keys/` in the folder, as its signed
op line, so an agent restoring with nothing can open its key before it holds the chain.

A key opened from `keys/` decrypts and nothing more. **A copy encrypts only to a public key whose record its own chain
fold accepted**: the folder is writable by anyone holding the token, so a key file planted there, sealed to every
member, would otherwise become the key new bundles are written to, and its planter, holding its secret, would read
them (§6.1).

### 2.3 Which key a copy writes to

**Proposed.** Before a push to an audience, a copy picks the audience's newest epoch, by its record's `(hlc,
endpoint)`, that its fold accepted and that was written after every removal of a holder of that audience it holds:
its own audience, or another's it writes into (an agent's entry into another agent's audience), which it encrypts to
without holding. When there is none and the copy is a full member, it makes one: a fresh key pair, its records
sealed to every live holder, written before the bundle that uses it. A reader, writer or agent with no fit epoch
pushes nothing to that audience and says it waits on a member.

A copy that only meets the vault learns of a removal only from the bundle that carries it, which a store or a token
holder can withhold. So it reads `keys/` too, and pushes only under an epoch at least as new as the newest
`vault_key` record of its audience there, by the record's `(hlc, endpoint)`. When the newest there is newer than
any its fold has accepted, or seals a newer epoch to a holder set that leaves out one it holds as a holder, it takes
that as a removal it has not been told of, pushes nothing, and waits for the bundle that carries it or a member. The
`keys/` file only stops it writing: it still encrypts only to a key its fold accepted (§2.2). A store withholding
from `keys/` as well is past this rule; what bounds it is that a removed holder loses its grant (§3.5). The pause
lapses: a record whose chain record has not come in eight pushes (never written, or a crash between the file and
the record) pauses nothing more, and the copy says so as it pushes to the key it holds (ístina, on #2385). One dated
past the clock bound pauses nothing at all.

Two members making a key at once each push to their own, and both records stand: a reader opens a bundle by the
id its header names and keeps every key it has been sealed. Their next pushes agree on the newer one.

A new holder is sealed every epoch the folder still uses, by the member that admits it or, for a standing, the
member that writes it, so a snapshot or bundle not yet compacted opens for it too.

### 2.4 Replacing a key when a holder goes

**Proposed.** A holder goes by `revoke`, `purge`, `erase`, `leave`, `revoke_standing`, a standing's expiry, a
`role` that filters it out of an audience, or an Ed25519 admin key's `remove_admin`, whose account doors held `all` (§1.8). A copy holding that record makes no further bundle under an epoch sealed to
the removed holder: the next push of any full member makes a new epoch first (§2.3). The remover is a member, holds
the record first, and so replaces the key at its own next push, which `expel` triggers at once.
An expiry is no record and no copy but a full member can replace the key, so a reader, writer or agent reads a
standing's expiry at each key record's own time and goes on writing under the epoch: one agent's code lapsing stops
no other copy until a member is online, as the expiry itself is soft until then (§4.2; da_gy8x7eg0).

A copy that has not yet heard of the removal (offline since) may push one more bundle under the old epoch. The
removed holder could read that bundle only with access to the folder, which §3.5 takes away once its grant's revoke
lands; the key replacement is the second lock, against ciphertext copied out or a revocation that has not reached
Dropbox yet.

### 2.5 What an old key still reads

Exactly the bundles and snapshots encrypted to it while they stay in the folder or in a copy made of it: data the
removed holder was entitled to read when it was written, nothing written after the replacement. Compaction (§1.5)
re-encrypts the living ops under the newest key and deletes the rest, so after a compaction and seven days, nothing
in the folder opens under the old key. Dropbox's own history of deleted files is not ours to clear; it is reachable
only through a valid token (§3.5).

### 2.6 The bundle cipher

**Proposed**, for ístina:

- A bundle is sealed to its audience's public key by `seal_grant`'s construction under a label of its own: a fresh
  ephemeral key per encryption (`eph` in the header), X25519 of it and the audience's key, then
  `SHA-256("datum vault bundle v1\n" || shared || eph || audience key)` as the AES-256-GCM key, the nonce fixed.
  A key is never used twice: a retried upload that had landed, or a compaction run again reusing its ULID, draws a
  new `eph`, and so a new key.
- The associated data is the header line's exact bytes, so a header moved onto another body, or another chain's,
  audience's or writer's name, fails to open.
- AES-GCM does not commit to its key. The key id in the header, a hash of the audience's public key, is checked
  before decrypting, and a holder tries only the one secret it names.
- No new dependency: `aes-gcm`, `sha2`, `flate2` and `ed25519-dalek` are in the workspace already, and `seal_grant`
  is the code.

### 2.7 Signatures stay

Every op inside a bundle keeps its endpoint's signature, and the apply checks it as for an op from a session. The
encryption is for confidentiality and to discard tampered files early; it is not what makes an op trusted. A
bundle's writer is said by its path and header, which anyone holding the token can forge, and is believed for
nothing but where to look.

---

## 3. The store

### 3.1 Dropbox's app folder

**Proposed.** A Dropbox app registered by vividn, with the **App folder** permission type and the scopes
`files.metadata.read`, `files.content.read` and `files.content.write`, and no other. Dropbox's developer guide: «A
dedicated folder named after your app is created within the Apps folder of a user's Dropbox. Your app gets read and
write access to this folder only.» A token reaches that folder and nothing else of the person's Dropbox. The app's
name names the folder (`Apps/datum`, say), and «once your app has production status, you can't change its name».
Every authorization names its scopes with `scope=`: asked without it, Dropbox added `account_info.read` to the
three (tested, §3.2).

**Built.** The app is registered («datum-sync-vault», redirect `https://datum.day/sync/dropbox`). Its app key is public
configuration, never in the source: datum.day reads `VITE_DROPBOX_APP_KEY` at build time (`web/src/lib/dropbox.ts`),
which the deploy takes from the repository variable `DATUM_DROPBOX_APP_KEY` (`.github/workflows/deploy.yml`,
every build it makes, a kept `/v/…` one too). A self-hosted build sets `VITE_DROPBOX_APP_KEY` itself, its own app's
key; a build with none asks for a key in the Sync widget. A release build of the CLI carries the same key, from the
same variable (`.github/workflows/release.yml`, read by `option_env!`), so `datum sync vault
connect dropbox` needs none; `--app-key` and `DATUM_DROPBOX_APP_KEY` at run time win over it, and a build with none refuses.

### 3.2 OAuth with no server secret: what Dropbox's docs say

Read on 2026-12-03 at docs.dropboxapi.com (`developers.dropbox.com/oauth-guide` now redirects there): the OAuth guide
(`/dropbox-api/docs/oauth`), the authorization reference (`/dropbox-api/docs/get-started/authorization`), the
`files/upload`, `list_folder`, `list_folder/continue`, `list_folder/longpoll` and `auth/token/revoke` references,
the request and response formats page, the performance guide and the developer guide.

- **PKCE for a public client.** `https://www.dropbox.com/oauth2/authorize` with `client_id`, `response_type=code`,
  `code_challenge`, `code_challenge_method=S256`, and the code exchanged at `/oauth2/token` with `code_verifier` and
  `client_id`, no secret. The app's «Allow public clients» setting covers PKCE.
- **Refresh tokens.** `token_access_type=offline` returns a refresh token, which «is long-lived and won't expire
  automatically», valid «as long as a user's approval remains valid»; a refresh is `grant_type=refresh_token` with
  `client_id`, no secret, and returns a short-lived access token (the examples say `expires_in: 14400`, the docs fix
  no lifetime).
- **Refresh tokens from a web page: a recommendation, not a rule.** The guide's «Summary» opens «Dropbox recommends
  the following:», and its row for a browser app reads «Use the OAuth code flow with short-lived access tokens with
  PKCE (no refresh tokens)», beside «Use the OAuth code flow with PKCE, with refresh tokens» for a desktop or mobile
  app needing background access. Nothing read says a refresh token is refused to a public client, to PKCE, or to a
  browser, and nothing gives a reason for the browser row; «Using Refresh Tokens» says only that a token «should be
  securely stored». The developer guide's «Production approval» names no token rule (its review criteria are the
  permission's breadth, a privacy policy, branding and terms). Tested, a page's own fetch gets one (below). So
  datum.day alone can connect: the page runs PKCE with
  `token_access_type=offline`, and seals the refresh token into the chain and the agent code at once, keeping it, as
  every member does, only sealed in its database.
- **A short-lived grant per code is not enough.** An access token lasts «generally long enough for a reasonable web
  session» (the sample says four hours), and an agent code lasts 30 days by default. Renewing one without a refresh
  token is the authorize page again, in a browser where the person is signed in to Dropbox: the guide says «the
  redirects will not require end-user input» and the reference documents `prompt=none`, but tested, every
  authorization showed Allow, and `prompt=none` got Dropbox's own error page (below). A sandboxed agent can do
  neither. So an agent's grant is an offline one, made on the page as the code is (§3.3), and the page departs from
  Dropbox's recommendation for that grant and each device's (open question 3).
- **Redirects.** A redirect URI must be registered exactly; all must be HTTPS but localhost. With no `redirect_uri`
  Dropbox shows the code for the person to paste, which suits a CLI. The authorize page must open in the system
  browser, never a web view.
- **Browsers.** The request and response formats page has a section on browser JavaScript and CORS preflight: send
  `arg` and `authorization` as URL parameters with `Content-Type: text/plain; charset=dropbox-cors-hack` and
  `reject_cors_preflight=true`. It does not say which origins are allowed, nor whether `Dropbox-API-Result` is
  exposed to a page; tested below. A token in a URL can reach logs; headers with a preflight are preferred where
  Dropbox allows them, and tested, it allows them.
- **Uploads.** One `files/upload` call holds at most 150 MiB. Modes: `add` (never overwrite), `overwrite`, and
  `update` with a `rev`, which with `strict_conflict` returns a conflict whenever the rev does not match: a
  conditional write, which this design does not need (§4.2). The exact result of `update` with `autorename` false on a
  mismatch is not spelled out; `strict_conflict` makes it a `conflict` error.
- **Cursors.** A `list_folder` cursor is long-lived but «may expire if unused for an extend time»; its error is
  `reset`. `list_folder/longpoll` takes the cursor alone, «No Authentication».
- **Limits.** «Dropbox does not publish exact rate limits»; they are per user who linked the app, a 429 carries
  `Retry-After`, and `too_many_write_operations` comes of contention. `insufficient_space` is the person's quota.
- **Development status.** A new app links to its developer's account and up to 500 users once enabled; once 50 have
  linked, the app has two weeks to apply for production or new links freeze.
- **Revocation.** `auth/token/revoke` «Disables the access token used to authenticate the call. If there is a
  corresponding refresh token for the access token, this disables that refresh token, as well as any other access
  tokens for that refresh token.» A person can also disconnect the app in their Dropbox settings.

**Tested** on 2026-12-04 with vividn on a development app, `datum-dev` (App folder, the three scopes, public
clients allowed, no secret anywhere): by paste with no redirect, and from a page served at a `localhost` origin.
Every grant was revoked or disconnected after.

- **A public client gets a refresh token.** `/oauth2/token` with PKCE S256 and `token_access_type=offline` returned
  a `refresh_token` beside a four-hour access token (`expires_in: 14400`), and a refresh with `client_id` alone
  returned a new access token. Both by paste and by the page's own fetch.
- **A page can do the rest.** From the page, `list_folder` passed both with an `Authorization` header (a
  preflight) and by the cors-hack form, `files/upload` with headers passed its preflight, `files/download`'s
  `Dropbox-API-Result` header was readable, and delete and revoke passed.
- **A second grant stands beside the first.** A second authorization by the same person, same scopes, gave a
  different refresh token, and both refreshed. `auth/token/revoke` with one ended it alone (`400 invalid_grant`,
  «refresh token is invalid or revoked») while the other still refreshed.
- **A revoke ends every access token of its grant.** Two access tokens minted from one refresh token, a revoke with
  the first: a call with each then got `401 invalid_access_token`, as the reference says.
- **A narrower grant is narrower.** Asked with `scope=files.metadata.read files.content.read`, a grant got exactly
  those two, listed and downloaded, and its upload was refused, `401 missing_scope`.
- **Every authorization showed Allow.** By paste, by a redirect to a person who had already approved the app (the
  default `force_reapprove` false), and each time again; `prompt=none` from the page got Dropbox's own `Error
  (500)`, twice. So no grant is made without a click (§3.3).
- **A disconnect looks like a revoke.** After the person disconnected the app in Dropbox's settings, an unexpired
  access token got `401 invalid_access_token` and a refresh `400 invalid_grant`, the answers a revoke gets.
- **Dropbox's Connected apps lists the app once and offers only Disconnect**, which ends every grant, and it still
  lists the app after every grant is revoked. So it cannot end one grant, nor show whether any is alive.

**Not found**, still to be tested before code: datum.day's own origin (only `localhost` was tested; nothing read says
Dropbox's CORS treats origins differently), and how long an idle cursor lives.

### 3.3 Grants: one per device, one per agent

**Proposed.** A second grant stands beside the first, revoking one ends it alone, and a grant is as wide as the
scopes asked for it (§3.2, tested). So every holder has a grant of its own (vividn, 2026-12-04: «yes grant per
agent», and of devices, «I guess I lean toward per device as well, I think it might be more intuitive for users»):

- **one grant per device**, made at its join by the Allow of the person whose Dropbox holds the folder, the
  **account holder** (§5): on the joining device when it is theirs, otherwise on one of their devices, which seals it
  to the joining one (§3.4). Read and write for a full member or a writer; `files.metadata.read` and
  `files.content.read` alone for a reader, which writes no entry, its describe and departure travelling by p2p as
  today. A device with no grant yet (the account holder not there to Allow) syncs through members by p2p, as every
  copy does today (§1.3), and the account holder's devices say it waits for their Allow;
- **one grant per agent code**, made when the code is made, on a device where the account holder clicks Allow, read
  and write for an agent that writes and read-only for one that does not.

**Each grant costs one Allow** on Dropbox's page: tested, no authorization skipped it (§3.2). Then removing a device
or an agent ends its grant alone and leaves every other device and agent working, and a device can end only its own.
The cost is the join: a device waits for the account holder's Allow, so another person's new device waits for them.

Two conditions come with it (ístina):

- **The escrow.** Dropbox's Connected apps lists the app once and offers only Disconnect (§3.2), so a grant is ended
  alone only with its own token. Each device's refresh token is therefore sealed in the chain to the account holder's
  devices as well (§3.4), so a lost or expelled device's grant is revoked without it. It adds no exposure: the
  account holder holds the account. It does concentrate: Dropbox knows nothing of the chain, so a holder device that
  goes keeps write and delete on the folder through every token it held in escrow, and revoking its own grant is not
  enough. So removing or expelling a holder device revokes every grant it held in escrow, done by another holder
  device (§3.5), and each of those devices Allows again: the escrow's cost, paid only when a holder device goes
  (ístina, on #2354). When the last holder device is lost, no device can revoke its escrow: its person disconnects
  the app in Dropbox's Connected apps, which ends every grant (§3.2), and every device Allows again.
- **The store pin.** The first connect pins the store in the chain, built (da-jwhg0, §1.6) for every store: Dropbox's
  `account_id`, an S3 store's endpoint, bucket and prefix, a directory's path, committed to in the clear and sealed
  as a value. A later grant on a copy that is no full member, a reconnect included, is refused, on screen, when its store
  is none of the chain's vaults': otherwise the vault moves to another account's app folder and the old bundles stay
  behind. A full member's adds a vault beside it, moving none (§1.6, da_o0iyrnwl). The account changes only by a move made as one (§5).

**Built: who holds a working grant, said by each device itself** (da_oi2rlnh0). A device's own `describe` carries
`vault`: `{store, works, at}`, or null for no grant here, which `sync status --json` gives each member and datum.day's
device grid draws, a mark per device in each database with a vault (filled: a working grant since `at`; hollow: no grant
here; ⚠: its grant stopped working; `?`: its datum has not said), under a row of the vault's own. It is written only
when it changes (`Db::vault_works`, `_meta` `vault_described`): an exchange that reaches the store says it works, only a
grant ended (`VaultError::Revoked`) says it stopped, and a forget says none, so a network coming and going writes
nothing. A build from before the key reads a describe by its named keys alone and ignores it.

The account holder's devices, the **holder devices**, have one root: the device that made the first connect. Another
endpoint becomes one only by a `vault_holder` record a holder device signs (§3.4), never by its own claim. A
member's word cannot be checked: every device's grant carries the pinned `account_id`, since each is the account
holder's Allow whichever device received it, so a member saying «I made my grant myself» would gain the escrow of
every device's token, and with it the power to revoke anyone's grant, and would count toward §5's «is any holder
device a member» (ístina, on #2336).

### 3.4 How the token travels

**Proposed.**

- **The names key travels by its own record**, `vault_names` (built, da-jwhg0, §1.6), with the store pin: a grant
  stays per device, never pasted between devices, and carries no names key of its own.
- **Not yet built: grants through the chain** (the grants beads, with the escrow of §3.3). **Until then** a Dropbox
  grant ends alone only by its own token, and Dropbox's Connected apps offers only Disconnect, which ends every
  device's: an expelled or lost device keeps listing, reading, deleting and overwriting bundles through its grant.
  The cipher keeps it to the epochs it held (§2.4), but deletion is its own power. The remedy, which `expel`'s and
  `sync vault`'s help say: disconnect the app at Dropbox and reconnect each remaining device. An S3 store with a key
  per device has no such gap: delete that key at the provider (ístina, 12-07).
- **Through the chain**: a chain record `vault_store {grant, to, eph, sealed}`, sealed as a key record is, one per
  recipient, carrying `{"store": "dropbox", "client_id", "refresh_token", "account_id"}`. `grant` is
  the device's endpoint key for a device's grant, sealed to that device and, as the escrow (§3.3), to each of the
  account holder's devices; or the agent's device key for an agent's grant, sealed to the full members only, so any
  of them can revoke it. Written by a full member, as a key record is. The store is pinned by `vault_names`
  already (§1.6), and the fold refuses a `vault_store` of another store, but for a move (§5).
- **An S3 key is never escrowed** (§3.7): its `vault_store` is sealed to its own device alone, or for an agent to its
  code alone, never to the holder devices or the full members, and carries
  `{"store": "s3", "endpoint", "region", "bucket", "prefix", "access_key_id", "secret_access_key"}`.
  The escrow of a Dropbox grant lets another device end it (§3.3); nothing a device holds ends an S3 key, so an
  escrow would only copy a long-lived secret onto more machines. Its key id is also in the record in the clear, the
  secret never, so every copy can name the key a removed holder leaves behind (§3.7).
- **To a holder device**: a chain record `vault_holder {endpoint}`, signed by a holder device (§3.3), makes that
  endpoint one; the fold refuses one signed by any other. Removing one is a record undoing it, `vault_holder
  {endpoint, removed: true}`, signed by another holder device. The last holder device has no other to sign it, so
  an admin's record, or the chain's removal of that endpoint, ends its holder status too, and its loss is §5's «no
  holder device is a member» (ístina, on #2354). A holder device seals to the new one every device's grant it holds,
  so it holds the escrow from then on.
- **In an agent code**: the code gains its grant, `{"store": "dropbox", "client_id", "refresh_token", "names_key"}`,
  in its ticket's `about`. The code already holds a secret that is the agent's identity (its device key), and is to
  be kept as one; the token adds the reach of the folder and nothing to what the code could already read once a
  member was online. **The grant outlives the code's expiry** until a member revokes it (§3.5), so for the build,
  `docs/agents.md` says that an agent code is a Dropbox credential too.
- **Never** in the folder, in a log, in `sync status --json` or in a backup: `db backup` leaves `vault_store`'s
  `sealed` as it is, readable only by the copies it was sealed to.

An access token lives in memory for the length of a command (natively) or a page (datum.day); only the refresh token
is kept, sealed in the database.

### 3.5 On removal

**Proposed.** When a holder of a grant goes (§2.4):

1. The first copy that holds the removal and the grant's token calls `auth/token/revoke` with an access token of
   it: for a device, the device itself as it leaves, or one of the account holder's devices from the escrow; for an
   agent, on its removal or its code's expiry, any full member. A revoke ends every access token of the grant too
   (§3.2, tested), so nothing outlives it.
   The record that it did is a `vault_store` of the same grant sealed to no one, so no other copy revokes it again.
2. **Until that record lands, every copy says so**: «<label>'s Dropbox grant: not yet revoked», in `sync status`
   and datum.day's ⚠. Each copy holding the token tries again at every `datum sync`, `sync run` tick and page sync
   until Dropbox answers, and an answer that the grant is already ended (`invalid_grant`, as after a disconnect)
   counts as done (ístina). A removal waits on the account holder's devices when only they hold the token.
3. The key replacement of §2.4.

No other holder loses anything: removing one device stops no one else.

A person who disconnects the app in Dropbox's settings ends every grant, each device's and each agent's; a request
then answers `401 invalid_access_token` and a refresh `400 invalid_grant`, as after a revoke, so a copy cannot tell
the two apart (§3.2). Every copy says «the Dropbox grants have ended: <account holder> reconnects», and a reconnect
is §3.2's flow again, one Allow per device and a new code per agent, the pin refusing another account. Dropbox's
Connected apps cannot show whether a grant is alive, so `sync status` does: each grant this copy holds or keeps in
escrow, live, not yet revoked, or ended.

### 3.6 The pluggable store

**Proposed.** The store is five calls, which a later relay implements as well: `list(cursor) -> (names, cursor)`,
`get(name) -> bytes`, `put_new(name, bytes)` (fails if the name exists), `delete(name)`, and `revoke()`, the grant's
end. A store whose refresh hands a new token (OneDrive's, §3.8) gives it by `renewed()`, which the
exchange keeps in place of the grant's. The design needs no compare-and-swap: `put_new`'s refusal of a held name is a put-if-absent, which a store
may lean on (§3.7). Everything else (the format, keys, cursors over bundle names, compaction) is the
store's caller's, the same over Dropbox, OneDrive (§3.8) and a relay. A relay would differ in who sees the metadata (§6.6), not in the
format.

### 3.7 An S3-compatible bucket

**Proposed** (da-yvq9g; vividn, 2026-12-05: «bring your own s3/r2 bucket»). Beside Dropbox, a person may keep the
vault in a bucket of their own: Amazon S3, Cloudflare R2, or any other server speaking S3's API. Read on 2026-12-05:
AWS's `PutObject` and `DeleteObject` references, its «conditional writes» guide, and the IAM and S3 user guides'
pages on access keys and example bucket policies; Cloudflare's R2 S3 compatibility table and its «Conditional
operations», «API tokens» and «temporary credentials» pages.

- **What a device keeps**: the endpoint (R2's `https://<ACCOUNT_ID>.r2.cloudflarestorage.com`, or
  `https://s3.<region>.amazonaws.com`), the region (`auto` for R2), the bucket, a prefix under it (empty for the
  whole bucket), an access key id and its secret. They are kept on the device that connected, in its database
  (`_meta` `vault_store`, local, never synced), as a Dropbox token is; their journey through the chain is the grants
  bead's (§3.4), and they are never in the bucket, a log or `sync status --json`. `datum sync vault connect s3` takes
  the secret from `AWS_SECRET_ACCESS_KEY` or stdin, never an argument, which any user of the machine can read, and
  keeps nothing the bucket refuses to list.
  The secret, and a Dropbox token, sit in that file unencrypted: whoever reads the `.db` (a copy, a backup made
  outside `db backup`, another user of the machine) holds the bucket's write key, so the file is guarded as the key
  is. If one leaks, `datum sync vault disconnect` ends the Dropbox grant at Dropbox, and an S3 key is deleted at the
  provider and a new one connected (below).
- **The five calls.** `list(cursor)` is ListObjectsV2 under the prefix, its continuation token the cursor. `get` is
  GetObject. `delete` is HeadObject then DeleteObject, since DeleteObject answers 204 whether or not the key was
  there. `revoke` forgets the key on this device and changes nothing at the provider (below). `put_new` is PutObject
  with `If-None-Match: *`. AWS's PutObject reference: «Uploads the object only if the object key name does not
  already exist in the bucket specified. Otherwise, Amazon S3 returns a `412 Precondition Failed` error», and «If a
  conflicting operation occurs during the upload S3 returns a `409 ConditionalRequestConflict` response. On a 409
  failure you should retry the upload», which the store does. R2's compatibility table marks `If-None-Match` on
  PutObject, and its «Conditional operations» page answers `412 PreconditionFailed`. A server that ignored the header
  would overwrite; the design does not rely on it, since every copy writes names no other makes (§1.1). S3 has no
  folders, so a name a longer one runs under (`c` beside `c/x`) is refused as held, by a listing of `c/` first, as a
  directory's name is in a directory; and a name under a blob's (`c/x/y` beside `c/x`) is refused too, by a HeadObject
  of each name above it, as a file holds no files. Both are checks before the put, so two writers racing could still
  make both, which no copy does: each writes only its own names.
- **Signing**: AWS Signature Version 4, written in datum over the HMAC-SHA-256 it already has for the account record,
  and checked against AWS's published example signatures. The request goes by `curl` with the request on its stdin,
  so no signature is in an argv. The bucket is addressed by path, `<endpoint>/<bucket>/<key>`.
  The endpoint must be https; plain http is taken only to this machine (`localhost`, `127.0.0.1`, `[::1]`), since
  it carries every request in the clear, and a signed DELETE seen on the way could be sent again while its
  signature holds.
- **Revocation is rotation.** A Dropbox grant is a token a person's Allow made, ended alone by its own revoke (§3.2).
  An S3 key is not: nothing a device holds can end it, and it works for whoever holds it until the person deletes it
  at the provider, R2's API token in the Cloudflare dashboard or an IAM user's access key in AWS. So a device's
  `revoke`, and `datum sync vault disconnect`, forget the key here and say to delete it there. Where §3.5 revokes a
  removed holder's grant, an S3 key is deleted by the person: its `vault_store` carries the key id in the clear and
  the secret never (§3.4), so every copy says «<label>'s S3 key AKIA…XYZ: delete it at the provider» until a copy
  records it said deleted, since no copy can test a key it does not hold. The same ids show two devices sharing one
  key, where removing either means rotating both (the grants bead).
- **Scope it.** Make a key that reaches the vault and nothing else, one per device where the provider allows, so
  rotating one device's key cuts that device alone, as §3.3 does with Dropbox's grants:
  - **R2**: an API token with «Object Read & Write», scoped to the vault's bucket alone. R2's tokens scope to
    buckets, «a set of buckets», not to a prefix (a prefix takes R2's temporary credentials, which expire), so give
    the vault a bucket of its own. R2 makes as many tokens as asked: one per device.
  - **S3**: an IAM user whose policy allows `s3:ListBucket` on the bucket with an `s3:prefix` condition on the
    vault's prefix, and `s3:GetObject`, `s3:PutObject` and `s3:DeleteObject` on `arn:aws:s3:::<bucket>/<prefix>*`,
    as the S3 user guide's «Grant users access to specific folders» does. A user holds at most two access keys, so a
    key per device is a user per device.
  - Never an account-wide key: an R2 token with Admin permissions, an AWS root or administrator key.
- **What a leaked key reaches**: everything its scope reaches, to read, overwrite and delete. Scoped as above, that is
  the vault's bucket (R2) or prefix (S3), what §6.1 says a Dropbox token reaches, over that bucket or prefix. A key
  scoped wider reaches every bucket and object its scope names, the person's other data among them, which a Dropbox
  token never does, the app folder bounding it (§3.1). The response is to delete the key at the provider and connect
  each device that held it with a new one.
  On S3 a bucket with versioning keeps every object a leaked key overwrites or deletes (a delete without a version is
  a delete marker; AWS's «Retaining multiple versions of objects» and «Deleting object versions»), unless the key may
  also `s3:DeleteObjectVersion`, which §3.7's policy does not grant; a lifecycle rule can expire the noncurrent
  versions. R2 implements no object versioning (its S3 compatibility table marks `PutBucketVersioning` unimplemented),
  so there a delete or overwrite is final.
- **Metadata**: the provider sees what Dropbox does (§6.6), and, where the bucket keeps access logs, the IP addresses.

### 3.8 OneDrive's app folder

**Built** for the CLI (da_zvr22xzz; vividn, 2026-12-17: «yes let's shoot for onedrive and google drive. They both work
without having to reauthenticate an agent every week though? That's too brutal»). Read on 2026-12-18: Microsoft
identity platform's «Refresh tokens», «OAuth 2.0 device authorization grant» and «authorization code flow» pages, and
Graph's «App folder», «Upload small files», «List children», «Download a file» and «Delete an item» references.

- **What a grant is**: a refresh token for datum's app registration (its client id `--client-id`,
  `DATUM_ONEDRIVE_CLIENT_ID`, or a release build's own), with the scopes `Files.ReadWrite.AppFolder offline_access`:
  the app folder (`special/approot`, «Apps/<app name>» in the drive) and nothing else of the drive, and a refresh
  token. Kept as a Dropbox grant is (§3.3), with the drive's id as its account, which the chain pins.
- **It lives while it is used.** A public or native client's refresh token lasts 90 days, and each refresh hands a
  new one whose 90 days start again; a single-page app's lasts 24 hours, fixed. So the CLI signs in by the device
  code flow, a native public client: `connect onedrive` prints Microsoft's page and code and waits while the person
  signs in there, from any device. Every exchange that refreshed keeps the newest token in place of the one it
  read (`VaultStore::renewed`), so a copy that syncs at least every 90 days never signs in again; one idle longer
  connects again. The registration must allow public client flows.
- **datum.day has none yet.** The single-page app registration is the only one whose token endpoint answers a page
  cross-origin, and its grant ends in a day; a native one's sends a page no CORS headers. A browser's OneDrive is a
  design call (da_ajvp1m5t).
- **The five calls**, on Graph, each name addressed by its path under the app folder. `list` walks the folder's tree
  a folder at a time, `children` paged by `$top` and Graph's `@odata.nextLink`, which is followed to Graph alone; the
  cursor is the walk. `get` reads the item, then its `@microsoft.graph.downloadUrl`, a pre-authenticated link sent no
  token; a folder is no blob. `put_new` is a PUT of the content with `@microsoft.graph.conflictBehavior=fail`, whose
  409 is a name held (a file's, a folder's, or one under a file). `delete` reads the item and deletes it by its id
  with `If-Match` its eTag, so a folder never goes whole. A 401 refreshes once and asks again.
- **Revocation.** Graph ends no one grant alone (`revokeSignInSessions` ends every app's sessions of the user), so
  `revoke` and `disconnect` forget the grant here, and removing the app from the account's apps
  (account.live.com/consent/Manage, or a work account's My Apps) ends every device's grant at once; a grant unused
  for 90 days ends by itself. What a leaked one reaches is the app folder, as a Dropbox token's (§6.1).

---

## 4. The agent's path, end to end

### 4.1 Before sessions

`datum sync chain agent` writes a `standing` record for a new device key and prints the code: the device secret, the
chain, the label, role, fields, expiry and the ticket's addresses. Before §4.2 was built, `datum sync restore` minted a
fresh endpoint, wrote its `claim` and dialed the ticket's addresses, and a member that answered wrote the `admit` at
its own clock, retiring the copy before. With no member online the restore failed.

The `admit` was a member's for a reason: the standing's expiry and revoke were judged at a clock the agent does not
control. A fresh endpoint admitted by its own claim could date that claim before a revoke, and the fold would take it.
§4.2's revoke names its sessions instead, which no clock dates around.

### 4.2 Admission with no member online: sessions the code's device certifies

vividn, 2026-12-03, on open question 1: «I guess option 1», continuity, and «If there are multiple agents writing
while your devices are offline, they should also be able to take in the other agent's entries and understand them.
The mailbox should allow reading to agents just like an online instance». An agent is a stranger to its own earlier
sandboxes and to every other agent while its admission waits for a member, so the admission cannot wait. And a
derived endpoint that resumes one seq run must learn its head from the folder, which any token holder can delete
from: delete its newest bundle and the next restore signs a seq twice, which `SHARED_KEY` refuses, killing the
endpoint (ístina). A lease file is deletable too.

**Built (da_9p5pq5yl), vremya's shape.** Each restore is a **session**: a fresh endpoint, as today, so no seq is ever signed
twice and nothing rests on what the folder lists. What changes is who admits it.

- **The certificate is the claim that exists.** A restore's `claim {endpoint, device_key, device_sig}` is already
  the code's device key signing «this endpoint, in this chain, is mine» (`bind_device`), and the endpoint's own op.
- **The fold admits it through the standing**, with no member's `admit`: a claim whose `device_key` holds a live
  standing makes its endpoint a session of that agent, with the standing's role, filter and any-entry grant. Every
  copy holding the standing and the claim agrees, so agent X applies agent Y's ops from the vault as soon as it
  pulls Y's claim, and a sandbox reads every earlier sandbox of its own.
- **Sessions do not retire each other**: two sandboxes running at once are two sessions. `datum sync chain list` and
  the grid show one row per agent, its sessions under it.
- **Revoking it is one record.** `revoke_standing {device, sessions: {endpoint: seq}}` names every session of the
  device the revoking copy holds and each one's head, after a pull of the vault. A session it does not name is
  refused whole, whatever its claim's clock, and a named one past its seq: the fold reads only the record set, as for
  a `revoke` with a seq (da-l0as8). So a code's holder cannot date a new session before the revoke. `expel` of an
  agent writes it, and ends the agent's grant (§3.5).
- **Several of them.** Two members revoking from different pulls name different lists. A session counts only if
  **every** `revoke_standing` of its device names it, and then up to the **lowest** head any of them gives: the most
  restrictive reading, which depends on the set of records and not their order. For the code: a test folding the
  records in both orders, and with a session one list names and the other does not.
- **An expiry is softer than today, and vividn chose it.** No record marks it, so a session's claim, self-dated
  before the expiry, is admitted until a member sees the expiry: the first full member online after it pulls and
  writes the same `revoke_standing`. What the code wrote between the expiry and that member stands. A member could
  cut at the last bundle Dropbox dated before the expiry (`server_modified`), trusting Dropbox for a time and nothing
  else; this design does not.
- **The cost**: every restore is an endpoint every copy's version vector keeps, so a daily agent adds about 365 a
  year to every vector and every handshake. A later record could close a retired session's seqs for good (its head
  fixed, its vector entry dropped); not in this design.
- **Compatibility: a sync floor.** A build before the rule judges a claim only by a member's `admit`, so it folds a
  session's ops out where a newer copy folds them in: the two would verify MISMATCH for as long as both run. So the
  build that brings sessions raises the sync floor (`SYNC_FLOORS`, da-ryhmi) and bumps `FOLD_RULE`: an older copy is
  told to update, membership crosses the floor as it does today, and no entry op does. Records stay readable both
  ways: a build before reads a `revoke_standing` by its `device` and leaves `sessions` alone, and holds the new
  `vault_key` and `vault_store` records as any record it cannot read. A `revoke_standing` with no `sessions`,
  written before the floor, keeps today's meaning: a session counts only where a member's `admit` of it precedes the
  revoke in the fold, which is how every agent copy was admitted before, and a session another's `admit` followed is
  retired where that admit was dated, as the old rule retired it (da_z6h7cw1d). Codes made before the floor keep working:
  their standing is the same record, and their next restore is a session.

How it is built:

- **The fold** (`chain/standing.rs`, `session` and `revoke_standing`): a claim of an endpoint not yet a member, its
  device's standing live at the claim's HLC, admits it, labelled as the standing; a member's claim changes nothing. A
  claim dated past the expiry admits no one, nor one dated past a revoke that does not name it. A member's `admit`,
  from before sessions, vouches for a session the claim admitted and retires no one (only an old `revoke_standing`
  reads the copies it superseded), so da-wtdw8's «in use in two
  places» notice is no longer made. A `revoke_standing` naming a session that is not a number is refused.
- **The expiry**: a full member writes the `revoke_standing` of each standing past its expiry, naming the sessions it
  holds (`sync_end_expired_standings`), each to its head there or the vault's, whichever is higher: at its vault push,
  after a bare `datum sync`'s sessions, and once a minute in `sync run`, never before an exchange (da_lxjorzhv). The fold
  keeps the lowest head any revoke names, so in a chain with a vault a member writes it only once a pull of its began
  past the expiry: one written from what it held before cut what a session pushed before the expiry, on every copy.
  Past the expiry by its clock, revoke written or not, no session of the code syncs with it: its door refuses a new
  claim whatever its date, and a session it admitted before, dialing or dialed, so a member whose pulls fail still
  ends the code where it stands. A claim made after the expiry but dated before it, pushed to the vault before that
  first pull, is named like any session the pull brings: no record dates it, so it is what the code wrote between
  the expiry and the member seeing it. Unsigned in a locked chain too: the fold takes one naming
  sessions as a message once it is dated past the expiry and only from a full member, so an agent's is refused.
- **The member's door** writes no `admit`: a dial carrying a claim is judged by the claim alone, and applied.
- **The restore with no member online**: kept before the restore (`datum sync vault keep`), the vault's grant lets the
  restore pull, after its dial finds no one. In no chain yet, the copy opens its door (§1.7) believing a record of
  the chain its code names, signed by an endpoint its code's ticket names, and reaches the folder under that chain's
  id; the bundles bring the chain, its claim folds after the standing, and the push carries the claim and what it
  writes. A claim signed before the pull is dated by the sandbox's clock, so one running behind the member that made
  the code by more than the time between the code and the restore folds before the standing and admits no one.
- **`expel`** of an agent, by its label, its device key or one session, writes one `revoke_standing` naming each of
  its sessions to its head in this copy's vector. The revoke rides in the epoch the expel made (§2.4), which no
  session reads, so a session after it does not learn it is refused: every member's fold refuses what it signs.
- **`chain list`** prints one row per agent, `agent <device>, N session(s)`, its sessions under it; the grid already
  shows one row per device.
- **What one session adds**: one endpoint, its `claim` (one chain record, 1.5 KB as stored, with no `deps`), and one
  entry in every copy's version vector and every handshake's, since §4.2 retires nothing. A `revoke_standing` names
  every session, so its size grows with them. No more than before per restore: a retired copy kept its vector entry
  too.
- **Compatibility**: the sync floor is schema 89, a migration that changes no table, and `FOLD_RULE` 9. An op the
  chain refused under the rule before (a retired copy's, a claim no member admitted) is judged again, as every refused
  op is, when the next chain record lands (a session's claim, an expel, an expiry's revoke); a copy upgraded then
  holds it as a new copy receiving it does.

As each restore is a new endpoint, da-jr2gp (a copy refusing a second dial from a copy it holds a session with)
meets a restore only as it meets one today, within one sandbox.

### 4.3 The path

1. **Connect.** On a member's device the person connects Dropbox once (datum.day: Sync widget, «Add Sync Vault»;
   CLI: `datum sync vault connect`, the code pasted). The device writes its own grant's `vault_store`, which pins the
   account, and the first epoch of `all`, and pushes. Each other device gets its grant as §3.3 says.
2. **The code.** «Integrate with AI» / `datum sync chain agent` on a member's device where the account holder clicks Allow:
   it makes the agent's grant (one Allow), the standing, a key record for the agent's audience sealed to the
   agent's device key (and, for a filtered agent, a first epoch of its own audience), pushes them, and prints the
   code, now holding the grant.
   **Built on the CLI** (da_qnot77ep; datum.day's form is its own bead): the grant is `about.vault` in the code's ticket,
   as `sync vault keep` takes one, in the clear, since the code already holds the device key that would open a seal;
   the join link a restore dials with drops it, so no member sees it. Dropbox: one Allow, `files.metadata.read
   files.content.read` alone for a reader; the device that made the code keeps it (`_meta` `vault_agents`) and its
   `expel` ends it at Dropbox, until grants travel through the chain. S3: the device's own key; a directory: its path.
   No names key: the agent's door gives it. A code grows from about 490 characters to about 920 with a Dropbox grant.
3. **Restore**, in a sandbox, no device online: `datum sync restore <code>`. It keeps the code's grant, refreshes an access token, reads
   `keys/` and opens its key with the code's device key, pulls the newest snapshot of its audience and every bundle
   after it, applies them, and holds the chain, the person's data as its level allows, and every other agent's
   writes it may read. It mints a fresh endpoint and writes its claim, which its own fold admits through its standing,
   and writes at once.
4. **Write**, then `datum sync`: its claim and its own ops, pushed to every audience that reads them (§1.3).
5. **Another agent** restoring meanwhile reads them, as far as its level allows.
6. **The person's device** comes online, pulls, applies the agents' ops, which its fold admits by the same rule, and
   relays them to the other devices by p2p and by its next push.

A light agent (`--window`) restores from its audience, which a member keeps windowed as a session sends it today.
A write-level agent reads only its own ops back.

---

## 5. A chain shared with other people

A chain may hold another person's devices. Its vault is in the Dropbox of the member who connected it.

- **What changes.** Their data, encrypted, sits in that member's Dropbox and counts against their quota. That member's
  Dropbox, and Dropbox, see ciphertext and its metadata (§6.6), never content. Every member is told where the vault
  is: `sync status` says «vault: Dropbox of <label>».
- **When the connector goes.** The connector is the account holder (§3.3). The other devices' grants are grants in
  their Dropbox, so once no device of theirs is a member, no copy pushes to that folder again, and its grants are
  theirs to end (a disconnect in Dropbox's settings ends them all). The folder stays in their Dropbox, with
  ciphertext under keys they held: data they could read as a member, nothing after. A member moves the vault (who
  may: below) to their own Dropbox, which pins their account, and the chain carries on there, each device and agent
  with a new grant (one Allow each); the old folder is the old member's to delete.
- **Who may move it.** A move is the one act that re-pins the account, so whoever may move can send the vault's
  future writes to an account they hold: the attack the pin exists to stop. While any holder device (§3.3) is a
  member, only a holder device may move. When none is, a move needs an admin of the chain, the authority that could
  have removed them, and not any full member, since «no holder device is a member» can be brought about by removing
  them. In an open chain, where any member may expel, any member may move (§6.7). Either way the move is its own
  record, `vault_move {account_id}`, never implied by a removal, and every copy that was a member when it was made
  shows it, «vault moved to the Dropbox of <label>, by <label>», in `sync status` and datum.day's ⚠ as «not yet
  revoked» is, until its person acknowledges it by the existing `sync chain ack`. A copy admitted after the move
  finds the vault where it is, and is asked nothing.
- **What the design refuses.**
  - A connection by a reader, a writer or an agent: only a full member connects, and only a full member makes keys.
  - Anything in the folder unencrypted but `keys/` (sealed) and a bundle's header (opaque names, a key id, an ephemeral public key).
  - A scope wider than the app folder.
  - A token pasted in from elsewhere: a grant enters the chain only from a member's own OAuth flow.
  - Moving a chain's vault by anyone but a holder device while one is a member, or, with none, by anyone but an
    admin (in an open chain, any member: §6.7), and moving it silently: a move is its own record, shown on every copy
    that was a member then. A connect or reconnect from another account adds a vault, never moves one (§1.6, §3.3).

A vault for a chain with no admin is allowed, as Easy Sync is: an open chain's members already trust each other to
admit.

---

## 6. Threats

For ístina. «Token holder» means anyone holding a refresh or access token of a grant.

### 6.1 A leaked token

It reads every file in the folder: ciphertext and its metadata (§6.6). It cannot read an op (no key), forge one (no
endpoint key), or plant a key (§2.2: only keys from accepted chain records encrypt). It can delete and overwrite. A
bundle deleted is a delay for every op a member or a person's device also holds: the deleted name drops out of the
listing, so its covers drop out of the vault vector every copy computes (§1.3), and the next push of any copy
holding the ops sends them again. A copy that only meets the vault (an agent) waits for that push. It is a **loss**
for an agent's ops whose sandbox ended before any member pulled them: nothing else held them. An agent that must not
lose a write keeps its sandbox until `datum sync` has reached a member, or writes again next session what it cannot
find. It can also fill the folder (§6.4) and withhold (§6.5). **Response**: `datum sync vault reconnect` revokes
the one grant it is and makes a new one (one Allow by the account holder); nothing in the chain changes. Dropbox gives
no way to tell a leaked token's use, nor whose grant was used: a leak whose grant is unknown is met by a disconnect in
Dropbox's settings and a reconnect of every device and agent (§3.5).

A leaked S3 key (§3.7) reaches what its scope reaches, the vault's bucket or prefix when scoped as §3.7 says, with
the same powers. No device can end it: the person deletes it at the provider and connects each device that held it
with a new one. A key per device makes one leak one device's rotation.

### 6.2 A stolen device

It holds its endpoint secret, every key sealed to it, and its own grant. Today's response, `expel` (`--wipe`), now
also revokes its grant, by the escrow, and replaces every key it held (§2.4, §3.5): the thief keeps what the device
already held and reads nothing after. A stolen device of the account holder also holds every device's grant in
escrow: each is revoked from another of their devices and made again (one Allow each), or the account holder
disconnects the app and reconnects (§3.5), the only way when it was the last holder device. A stolen device that is
never expelled reads on, as it would sync on today.

### 6.3 A removed member, or a revoked agent

It keeps what it pulled. With its grant revoked it cannot list the folder; with the key replaced it could not read new
bundles if it could. A bundle a not-yet-told member pushed under the old key (§2.4) is behind the revoked grant.
What remains: a removal no member has acted on yet (the remover offline straight after `expel`, or an expiry no
member has seen), and a revoke no holder of the token has reached Dropbox with yet, which every copy shows as «not
yet revoked» until it lands (§3.5). An expired agent code keeps its grant and goes on writing until a member is
online, and what it wrote meanwhile stands (§4.2).

### 6.4 A malicious member filling the folder

Every token holder may write anywhere in the app folder: Dropbox has no permission per path. A member, reader, writer
or agent could fill the person's Dropbox until `insufficient_space` stops every push. Bounds: a copy downloads no
bundle over 16 MiB and no more than 64 MiB in one pull in all, whatever path it sits under; compaction deletes files whose writer is no
live member, that do not open, none of whose ops verify, or that carry another endpoint's ops under the name of one
that relays nothing (§1.5); a full member's push deletes bundles under an endpoint the chain removed. A forged bundle
of real ops, replayed, covers only what it truly holds (§1.3) and is a duplicate compaction removes.
A member flooding with valid ops is a member doing harm, met as one: expel it, and its grant and keys go with it.
Every device and agent holds a grant of its own (§3.3), so each is cut alone.

### 6.5 Dropbox, or a store that lies

It can withhold, delay, replay or reorder files. Ops are idempotent and signed, so a replay changes nothing and
withholding delays; p2p carries records independently, so a removal cannot be hidden from a copy that also meets a
member. A copy that meets only the vault reads `keys/` against it (§2.3). It cannot roll back a key (§2.2), and a header pointing at the wrong key fails the AEAD.

### 6.6 What leaks as metadata

To the folder's owner and Dropbox: that the person uses datum, how many chains have a vault, how many audiences
and writers each has (opaque folder names, `N(x)`, §1.1), when each copy pushes, and how large each bundle is. A
token holder knows the names key and so reads the names too: the chain id, every writer's endpoint and each
audience, as a member does. Bundle sizes are not padded in this design (open question 4). A relay vividn ran would
see what Dropbox sees, and the IP addresses.

### 6.7 A member of an open chain moving the vault

In an open chain a move is as trusted as an expel: any member may make one. Choose an admin chain if the vault's
storage must not follow one member. A move there adds availability, not reading: every member already reads what the
vault holds, and afterwards the mover holds the folder (ístina, on #2354).

---

## 7. Backups: a store of their own

`datum backup`'s rotation can go to a store as well as a directory (da-9g5w9): `datum backup connect dropbox` or
`connect s3 …`, then `--to dropbox:` or `--to s3:` wherever a DIR goes. A backup there is what it is in a directory,
a gzipped JSONL of the live entries, which any tool reads and `datum db restore` reads back. It is **not encrypted**:
vividn, 2026-12-05: «a user should be able to easily grab and use a backup even if everything has collapsed around
them, so data loss with encryption is a concern of mine here». No key the person could lose stands between them and
their record. It is readable by them and by their storage provider, and `connect` and `--auto` say so.

**Never in the vault's folder.** A Dropbox grant reaches its whole app folder (§3.1), so a plain backup there would be
read by every agent's grant and by a leaked one. Backups use a second Dropbox app, «datum backup», with its own folder
and its own grant (vividn, 2026-12-05: «a second app is probably the way to do it, rather than trying to combine
them»), its key `--app-key` or `DATUM_DROPBOX_BACKUP_APP_KEY`; on S3 or R2, a bucket of their own, or a prefix with a
key of its own. Both production apps are vividn's to create. «datum backup» must be an **App folder** app: `--app-key`
takes any app's key, and a Full Dropbox app's grant reaches the whole account ([Dropbox's developer
guide](https://www.dropbox.com/developers/reference/developer-guide): an App folder app reads and writes one folder
under Apps/ alone). Nothing here can tell the two apart from the grant, so the help and this section say it.

**No escrow** (ístina, 12-05). Only the person's own devices hold a backup grant, never an agent, so no chain record
carries it. Each device keeps its grant in its data directory, `backup-stores/<store>/store.json`, readable by its
user alone: «never an agent» holds for what the chain carries, and any process running as that user reads the file.
A lost device is handled by Disconnecting «datum backup» in Dropbox's Connected apps, which ends every
backup grant; the remaining devices connect again, and the vault is untouched. Until then a stolen device's grant
cannot read a backup on Dropbox, or with an S3 key scoped to write (on R2 the key reads too: no write-only token,
below), but can overwrite or delete every backup there, those written before the loss included, and it
goes on reaching every backup written after: a plain folder has no sealing to keep future data from it, as the vault's
new key does once a holder goes (§2.4). Each provider's undo is below.

**Write, not read.** In a collapse the person downloads a backup from Dropbox's website or the bucket's console, not
through datum, so the writer never reads one. The rotation's index stays on the device beside the grant, and a slot's
file only until the store holds it (a connect to another store removes the files still waiting, which exist nowhere
else, and the next step takes a fresh one); each step puts its slot (`put_new`) and deletes the slot it replaced, by the name
the index kept, and lists nothing. So the Dropbox grant asks for `files.content.write` and `files.metadata.read`, never
`files.content.read`: Dropbox's pages map `/files/upload` to `files.content.write` and downloads to
`files.content.read` (dropbox.tech, «Migrating App Permissions and Access Tokens»), and the store's delete reads a
file's revision first (§3.6). A Dropbox moderator says the write scopes depend on `files.metadata.read` anyway, so a
stolen token lists names, sizes and dates, never contents. `connect` prints the scopes Dropbox granted; that a token
asked for these alone carries no `files.content.read` is checked against a development backup app, not yet done. On
S3 the handle is blind (`S3Store::blind`): a conditional PUT alone, and a DELETE with no HEAD first, so a key with
`s3:PutObject` writes, and with `s3:DeleteObject` too it rotates. `connect` writes and deletes a check file, and a key
that cannot delete is said, its rotation deleting nothing: a lifecycle rule on the bucket ages old slots out. R2's
tokens have no write-only kind: an API token's object permissions are Object Read & Write or Object Read only
([R2's authentication docs](https://developers.cloudflare.com/r2/api/tokens/)). Its temporary credentials take a list of
actions, but they expire, which a timer's grant cannot. So on R2 the key reads too, and is ended as the Dropbox grant is.

**What a stolen grant can still do, and its undo** (ístina, on #2380). It cannot read a backup's contents (Dropbox; S3
with a key so scoped), but it can delete and overwrite what the store holds, the backups written before the loss too.
Each provider keeps an undo, checked against its docs on 12-06:
- **Dropbox.** The grant deletes with `files/delete_v2`, which Dropbox keeps: a deleted file is restored from the
  website's Deleted files, and an overwritten one from its version history, for 30 days on Basic, Plus and Family, 180
  or 365 on the others ([deleted files](https://help.dropbox.com/delete-restore/recover-deleted-files-folders),
  [version history](https://help.dropbox.com/delete-restore/recover-older-versions)). `files/permanently_delete` takes
  `files.permanent_delete`, a scope only a team-linked app holds (Dropbox's moderators on its forum), and the grant
  never asks for it.
- **AWS S3.** With the bucket's versioning on, a DELETE naming no version adds a delete marker and an overwrite a new
  version: the earlier one stays, restored from the console. Only `s3:DeleteObjectVersion` removes a version
  ([Deleting objects](https://docs.aws.amazon.com/AmazonS3/latest/userguide/DeletingObjects.html)), so the key holds
  `s3:PutObject` and `s3:DeleteObject` and neither it nor `s3:PutLifecycleConfiguration`, which AWS names beside them as
  what removes data. The rotation's deletes then leave noncurrent versions: a lifecycle rule expiring them after N days
  frees the space, and N is the time an undo has.
- **R2.** No versioning (`PutBucketVersioning` is unimplemented, [S3 API
  compatibility](https://developers.cloudflare.com/r2/api/s3/api/)), so a stolen key deletes and overwrites for good,
  unless a [bucket lock](https://developers.cloudflare.com/r2/buckets/bucket-locks/) rule keeps each object for its days:
  it blocks overwrites and deletes, and lets new objects in. The rotation's own deletes of a locked slot then fail, and
  each run tries them again until the lock lets go (`deleting.json`).

`connect` says the same in a line for its store.

**No grant at all.** Where the person's own sync client runs (Dropbox's, iCloud's, Syncthing's), `datum backup --to
<a folder it syncs> --auto` needs no Allow and no key; the help names it first.

**Not yet:** a passphrase to encrypt a backup (age, opt-in, off by default, with a plain warning that the passphrase
is the only way back); datum.day's «Back up to my Dropbox» switch.

## Open questions

1. **Settled: continuity** (vividn, 2026-12-03, §4.2), by sessions the code's device certifies, a fresh endpoint
   each. For ístina: the fold rule that admits a claim through a live standing, and `revoke_standing`'s session list
   as what keeps a revoked code from dating a new session before it.
2. **Settled: key records as chain records** (§2.2). ístina: one record per holder per epoch growing the chain is
   acceptable at this scale; the sessions' vector entries (§4.2) are the cost to watch.
3. **Refresh tokens from a web page** (§3.2): Dropbox's guide recommends against them for a browser app, without a
   rule or a reason. **Answered technically** (tested, §3.2): a page's own fetch gets one with PKCE and no secret,
   and refreshes it with `client_id` alone, from a `localhost` origin. Still open: datum.day's own origin, and
   whether Dropbox's production review accepts it, to ask before applying; if it does not, a person with only
   datum.day has no lasting grant, and the vault is for people with a CLI too.
4. **Padding**: pad bundle sizes to buckets, so a push's size says less of what it holds?
5. **Settled: second authorizations** (tested, §3.2). A second grant stands beside the first, a revoke ends one
   alone, and a read-only grant is read-only. So a grant per device and per agent (§3.3; vividn, 2026-12-04), each
   at one Allow.
6. **Who the chain counts as the account holder's devices** (§3.3, §3.4): the escrow is sealed to them and the
   pin is theirs, but the chain knows endpoints, not people. Proposed (ístina, on #2336): one root, the device that
   made the first connect; another endpoint becomes one only by a `vault_holder` record a holder device signs, never
   by its own claim, and stops being one by a record undoing it, signed by another holder device, or, the last, by an
   admin's record or its removal from the chain (§3.4). A member's own word that it made its grant in a browser
   signed in to the pinned account cannot be checked (§3.3). Removing a holder device revokes every grant it held in
   escrow (§3.3).

## Not in this design

The code; Google Drive (its web flow wants a client secret and app verification, per vremya's notes, unchecked
here); the hosted relay, beyond the store interface it would implement (§3.6).
