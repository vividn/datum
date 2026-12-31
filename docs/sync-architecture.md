# Sync architecture: how Easy Sync is built

Moved out of `AGENTS.md` (da_e4ma0dol), which points here. Read it before any change under
`crates/datum-sync-wire/`, `crates/datum-sync/` or `crates/datum-core/src/db/sync/`, or to the vault
(`docs/sync-vault.md`). `docs/sync.md` is the user's guide.

The relay sync is deleted; p2p «Easy Sync» replaced it. Its core is in
`crates/datum-core/src/db/sync.rs`: every entry change emits a signed op beside
its `history::record` (endpoint key in `sync_local`, HLC, the change's own `raw`
line, its key-level `effect`, its `origin`: user, host, installation, program,
version and the `DATUM_SCRIPT` name, each where known, which `datum history`
shows, da-zjc9w), its `author` (`user@host`: `getuid()`'s passwd name and the
host name, no env override, none in a browser; `entry_history.author` names it
for each change, the op's on a copy applying it and NULL for an op without one,
and `entries.author` the latest, kept by a trigger and read by no fold or row
hash, da-zpc98; a writer's, which only its signer vouches for, as `writer
<label> <endpoint id head> (says <user@host>)`, its `origin` so in `datum
history`, da-e0az1, whose `--json` carries the whole id, `writer_endpoint`,
da-hk4ws), and an entry's row is the FOLD of its ops in HLC order, so
the same ops in any order give the same row.

### Conflicts and restored rows

Its conflicts are part of the fold (da-05rkv): the `conflicts` column names each
key two ops set without seeing each other's (and a delete against an edit made
without seeing it), derived from the ops alone, so every copy holding them
agrees; an edit that saw every side — `datum conflicts resolve` — settles it on
each copy it reaches. A key's sides are lettered A, B, … in the column's order,
the fold's, so the letters are every copy's (da-07594): `resolve` takes
`KEY=a|b|<value>` picks, and for the keys not picked one of `--use-a | --use-b |
--prefer-a | --prefer-b | --merge` (`datum_parse::combine` over A and B,
`deleted` a key like any other); with no strategy named they keep what the entry
shows, so a bare `resolve` settles and changes no data. Two copies' creates of
one field at one instant are ONE entry in every arrival order (da-vkeg0): a
create's `deps` name all its copy held, as a slug's move's do, so it joins an
entry that had its slug for a stretch whose end it never saw, begun by an op
that never saw it (da-8mh8i), and a retime of either row moves the one entry —
a conflict only when both did.

`db restore --merge` is a sync from a copy frozen at the backup (da-4ldvb): a
backup's entry whose slug or state's instant a live one holds gets a row with a
hid of its own and a `restore` op, the one kind that saw nothing, so the fold
merges the two and derives their conflict, its side's device `backup`. Its
`deps` name all its copy held, as a create's do, though not as seen: every copy
applies it after them, under the entry it went under there (da-oeeus). Two rules are a restored row's
alone: it takes the identity from no row that was not restored, so the live
entry keeps its hid, and as a tombstone it is no part of the entry it went under
— which is `undo` of the restore, exactly, on every copy.

`rename OLD NEW --merge` (da-icna7) brings in an entry that lands on one of NEW's
and differs the same way: a `restore` row with a new hid, its old row deleted
naming it, since `superseded_by` stands once set and a row moved in by an edit
could not be undone out. Its side's device reads `backup`.

`rename FIELD --state OLD NEW` (da-zbkqb, `db/rename_state.rs`) renames one
state of one field in place: every live entry holding it — its state, a list's
member, an object's `id`, `following_state`, `-l`'s, an `end -l`'s
`data.last_state` — and the spec's `allowed_states`, `archived` and state-keyed
maps, edited as JSON so a key this build does not read stays; its word
follows. Each row an edit that syncs, the whole one write and one `undo`. NEW
known to the field, a deleted entry's included, takes `--merge`, NEW's spec
keys winning; a `state_lookup_field`'s document keeps its name.

### History and the clock

An entry's history is read from the same ops (`db/sync/versions.rs`, da-s4erq):
a version per op in fold order, a `fork` where a key became contested and a
`join` where an edit settled it, so `datum history`, `why --full` and `revert
--to-version` number the same versions on every copy; `entry_history` is this
copy's undo journal alone. A copy's HLC passes only the ops it has applied, and
a received op more than five minutes ahead of its clock (`MAX_CLOCK_AHEAD`) is
held until the clock catches up, its device named by `sync status`.

### The transport

The hidden `datum sync pipe vector / ops / apply / verify` move ops as JSON
lines over a pipe. The transport is iroh (`crates/datum-sync`, behind
datum-commands' `net` feature, so the CLI's wasm build has no iroh): the iroh
endpoint key IS the db's endpoint key, copies join a sync chain with one-time
invites (`sync chain invite` / `join`; the invite is a datum.day join link,
`/sync/join#<ticket>`, which `join`, a browser and the page's prompt bar all
redeem, so a browser can join a chain as well as start one), only members are
served (`sync_peers` is just where they were last seen), and bare `sync` / the
hidden `sync run` swap vectors and ops until neither moves, with every member
this copy has an address for.

A connection outlives its session (da-3jcth): two copies whose handshakes say
`keeps` run the next session with each other, dialed or served, on a new stream
of it, so a write's push pays no connect; it closes once idle 90 s (three of
datum.day's 30-s pulls), and one that died costs a failed stream, then a fresh
connect. A dial still connecting when a session the peer dialed leaves one
kept runs on that one, closing its own as busy (da-qv0do). `sync run` and
`sync -v` say «on the connection kept».

`sync -v` says each step on stderr as its sessions go: the member met, the ops
received, sent and applied, the verify (da_3rhgjr9b). A `sync run` it asks sends the
steps as `{"step": …}` lines, only to one that wrote `steps` to its socket: a datum
before it reads each line as a session's answer.

`DATUM_SYNC_BIND=<ip:port>` binds one address with no relay or discovery (the
tests), `DATUM_SYNC_RELAY=<url>` one relay and nothing else. With both, that relay's
endpoint binds that address alone, as a test must: a relay's binds every address otherwise.
`sync relay <URL>` sets that relay for one copy, under the variable: kept in its
`_meta`, never synced, and read by datum.day's endpoint from `sync status --json`'s
`relay`, which its settings sheet sets (da-yts41).

### A session: handshake, rounds, verify

Each copy says what it runs in the handshake — `datum` (the build) and `schema`
on `Hello` and `Welcome`, defaulted so a copy one version back still reads them
— and the other records it (`sync_peers.datum` / `schema`, in `sync chain
list`). A copy behind a member's schema syncs on and warns to upgrade, once per
new version on stderr and for as long as it lasts in `sync status` and `datum
check` (da-3zqyv). A migration that changes the shape of what syncs raises the
SYNC FLOOR instead (`SYNC_FLOORS` in `migrations/mod.rs`, da-ryhmi): each side
says its floor in its handshake, and no entry op crosses it either way; the
copy below is told «update datum to sync with <member>: it needs schema N, this
copy runs M», and what it wrote waits, unsent, until it updates. Membership
crosses (da-52vdj, vividn: «Membership can cross the floor even if ops
cannot»): two copies whose handshakes say `crosses` run the store's handshake,
so an invite is redeemed and the peer recorded with its schema and floor
(`sync_peers.floor`), then swap the chain's records alone (`members` in the
wire crate) and hold what they lack (`Db::sync_hold_records`, which drops any
line that is no record), waiting on the entry ops before them. The session is
no sync: its report carries the floor's words (`Report::floor`), recorded as
its error, so `sync status` says who must update and `datum sync` fails, while a
`join` joins. The chain a copy serves and shows (`Chain::served`: `chain list`,
`status`, `grid`) reads those waiting records, and a copy joining reads them
too, so a joiner is a member at once; a member shown a dialer's records keeps
them, so a third copy hears of the joiner in its first session with it, before
any entry op. A vault bundle says its writer's schema and floor inside its seal,
and a pull across a floor holds it as a session does (docs/sync-vault.md §1.2,
da_t3jtoxki). `sync grid` marks a member across a floor on its cell (`apart`:
which must update, the two schemas, the floor; `Db::sync_floors_apart`), as last
read, each read with its time (`sync_peers.version_at`: a handshake's now, a
bundle's its name's ULID; a member met only through the vault gets its row from
its bundle, da_jcu6tib7), so a bundle written before a read lowers nothing, and
an entry op the member signed after it, applied here, clears the mark
(da_lgraujlz). A
dialer that does not say `crosses` is still refused before the handshake; an
acceptor that does not (a copy from before floors, which welcomes into a sync)
is sent nothing once welcomed and closed: the joiner records where it joins
through, and finishes there once that copy updates
(`DATUM_SYNC_TEST_BEFORE_FLOORS` plays it in the tests). A joiner whose
admission only waits writes no `describe` until the chain applies.

A round carries at most 8,192 ops, the lowest by HLC so each applies whole, and any
later one their deps name (a refused op moves no clock, so one that saw it may sort
before it), and applies before the next is sent; a member's refused op is sent as any
is, a revoked one's too, since a copy not yet told of the revoke may have signed
ops that name it (da_idd1d9vc); a non-member's stays where it came: no op names it in
its deps, and one signed before that waits for it on no copy (da_3rhgjr9b); rounds go
on while full, so a big catch-up finishes in one session and one cut short loses a
round (da-ymgiv).
A round arrives whole before it applies, so a copy
asks for 256 ops first and then twice the last while one lands within 8 s
(`Ask.round`, where both handshakes say `sizes`), and its chunks double only while
one lands within 2 s (`LANDS`), never shrinking: a page open a few seconds keeps
what it applied (da-vvwzl). Past its limit either still doubles after the first, and while twice the
ops took under half again the time: a run that costs seconds whatever it brings held
every chunk at 64 ops (da_1s22oxyu). A copy before it sends whole rounds.
A copy in a session with several members at once splits what it lacks between
them (da_vyivb6v4, `split.rs`; [what it gains](dev/relay-speed.md#several-senders-at-once)):
where both handshakes say `splits`, a request may name a chunk (`Ask.part`), a
place in the ops past one vector, lowest HLC first. Each session takes the next
chunk as it ends its last, its size grown by how fast that came, so the faster
member brings more; the last ops are shared out. One come early waits in memory, at
most a round (8,192 ops), and all apply in order, each checked as any op is. A chunk whose
session ends goes to another, and one later than an idle session would take
itself is asked for again. A chunk counts as long as it was asked for, whatever came
beside it (a `purged` word, ops whose HLC ties with its last), and one cut short by such a tie
ends no split (da_54x0fjo2). An op refused is logged as from the member that sent
it, whichever session applies it. Members holding not quite the same ops cut chunks a
few ops apart: what is missing between two is asked for alone, and once nothing is
on its way a request goes by this copy's own vector again, so a wrong cut costs
ops sent twice, never one lost. A session with nothing to ask for waits 2 s at most, then
asks for nothing, so copies waiting on each other never stop.
To a copy before `splits`, two members send the same round: one that applied a
full round it mostly held already sends `end` for its next vector, and that
session ends there, the other carrying the catch-up (da-3l8ay, a handshake's
`ends` says a copy reads it).
A copy holding seqs only provisionally (stubs a sender's `purged` word filled, their
HLC empty, and a purge floor's seqs past what is settled) names them beside its vector in each round's request, per endpoint as runs,
and a peer holding the signed op at one sends it whatever the vector says; one holding
only a stub sends nothing (da-x5k3x, `Db::sync_provisional`). It goes where both
handshakes say `asks`: a copy before it is sent the vector alone and sends by vector.
A request names at most 4,096 runs, taken round-robin across endpoints, each one's lowest
first, so an endpoint's never-filling stubs delay only its own later ones (da-h0tit), and
a sender refuses one naming more whole, in words (`MOST_ASKED`, da-f3ee1).

A session ends by comparing state hashes: `verify ok`, `verify MISMATCH` when
they differ over the same ops, and with one copy ahead of the other — a reader
holding what a member lacks, which it never relays — «not verified: R is N
changes ahead of this copy», `pending` in `sync status` and no error (da-t3ey2);
a copy whose vector moved between the last round and its hash (a write, another
session) sends `moved <hash>`, and both say «not verified: X changed as it
verified», never a MISMATCH (da-o2arv). The hash is the sum, mod 2^256, of
each row's SHA-256 (da-9ln3s), kept as rows change: each row's part is kept
(`sync_row_hashes`, per `row_hash_rule`: the schema and what this build
hashes probe rows to, so a deploy hashing a row as the last did reads none,
da-vpwkw, and up to six real rows hashed again at each verify, every row
read again where one differs, da-g9wph), triggers on `entries` name every row a write
touches (`sync_rows_changed`), and a verify reads those rows again and no
others, so a session that brought 20 ops hashes 20 rows whatever the history.
A sum of hashes binds copies that are not trying to fool each other, and is
not collision-resistant against chosen rows (da-eh3wq): nothing outside one
person's devices attests to it, and an anchor would need a Merkle root,
MuHash, ECMH or LtHash. Two copies verify by it when both handshakes say
`sums`; with a copy before it, both send the ordered hash it knows (`sync
pipe verify --ordered`), kept until an entry changes (`sync_state_hashes`,
da-4be5x). A round reads each endpoint's ops from its `since` on, by the
primary key, and no other op. The entries no op covers, the baselines a
session signs and `sync status` counts as «to send», are kept by triggers in
`sync_uncovered` (da-8hfta), so neither reads every entry; `sync check`'s
`sync_no_op` reads them all, and is its control.

A session that gives up says why as it closes (da-s9rwd): `timed out` or
`failed`, so the other copy reads «closed by peer: timed out (code 0)» and not
«closed by peer: 0»; on a kept connection a reset's code says it, which reads
«the other copy timed out». Either stays a failure on both copies, retried as
any is: the session did not finish, whichever side stopped waiting.

### Who dials whom

Bare `sync` on a copy a `sync run` serves dials nothing itself: it connects to
the run's socket beside the database, `<db>.sync`, and the run dials every
member at once and answers each session's line, so the endpoint key is bound
once and the traffic is not doubled; with no run listening it dials as before
(da-tltjj). A run holds `<db>.sync.lock` while it serves, so a second run on
the copy is refused, and only a socket left with the lock free, a killed run's,
is replaced (da_hzgdb4vp).

A person waits on that bare `sync`, so either way its dial reaches a member in
5 s or calls it offline (`Asked` in the wire crate, da-75rbi), counting from
when it dials, and it waits for no relay, before the dial or after: its Hello
says the address as far as it has got, and a peer told one naming no relay keeps
the relay it held (`keeping_relay`, da-d750q). A copy before that keeps none
until a dial of a `sync run` tells it again. A kept connection's first reply
takes half of the 5 s. A session
once connected keeps the idle limit's whole minute, and a `sync run`'s own
rounds, `connect` and a grant's join keep the minute for the dial too.

A dial that fails blames this copy's relay only where iroh saw that relay fail:
one still connecting says either side may be off (`unreachable` in the wire
crate, da-2vx8s).

`sync run` tries a member it failed to reach again after a minute, the gap
doubling to half an hour, dials every member when it starts or its address
changes, dials no member it is already in a session with unless `datum sync`
asks, and a failure the peer's row already says writes nothing (da-u1ul1).

Two copies that dial each other at once keep one session: the higher endpoint
id, welcomed by a peer whose own dial it is serving, closes its dial as busy,
which neither side records, and the lower id's carries both ways (da-vj3ly).
A dial past its handshake carries either way, and the peer's dial reaching it
only then is refused as busy (da-mghh3).
Each handshake names its process (`boot`): a dial from a peer's process other
than the one a session this copy holds with it ran in, a page since reloaded,
closes that session and waits it out, never running beside it, where it waited
until the dead connection timed out (da-vvwzl).
A dial a `datum sync` asked for, closed so, waits the served session out and
dials again, so what it prints is its own verify (da-221fe).

Each side says in its handshake where it last saw the chain's members (`known`
on `Hello` and `Welcome`), and the other keeps what it has not itself seen once
the session has synced, so two copies one inviter admitted dial each other
(da-fly3f), and what it has seen once its last dial there reached nothing, so a
browser that moved relay is found again (da_0qytjlc9); a member with no address
yet is named as one by `sync` and `sync status`, with nothing «to send».
`sync status --json`'s `last_heard` is when a member signed its newest entry op
this copy holds, through any copy: when it wrote, not when it synced, so a
device that only reads never moves it; the grid's details say it as «wrote its
newest entry».

Beside `known`, each handshake carries `presence` (da_hovcm9gb,
`db/sync/peers/presence.rs`): the copy's own word that it reaches the chain now,
`{"presence": <endpoint>, "at": <RFC 3339>, "sig": …}`, signed by its endpoint
key over a domain tag, the chain id, the endpoint and the time, and the newest
word it holds of each other live member, as that member signed it. The other
keeps them once the session has ended well, the newest a member, in `_meta`
`sync_presence`: local, never an op, so no entry noise and nothing in the
person's data. A word only its member's key makes, so no copy forges another's
presence and a replay is only older; one more than five minutes ahead of this
clock is dropped. A session costs one signature each side and at most one line a
member each way; what is kept is one line a member, the newest. An expelled,
left or purged member's word is neither passed on nor read, and the next keep
drops it. `sync status --json`'s `reached` is the later of the word held and
this pair's `last_synced`: when the member last reached the chain, as far as
this copy knows, so a device that only reads, met by a third copy, is seen as
there. The grid draws the latest of that and `last_heard`, as «reached the
chain». The vault does not carry the words yet.

### One at a time: the apply gate, BUSY, the write lock

One session applies into a database at a time, in any process (`<db>.applying`,
da-h31wt): another waits its turn sending BUSYs, a copy applying refuses a new
session as busy and pushes to every member once done, and neither side counts
busy, or giving way to a write, as a failure. A `datum sync` dials on while its
own copy applies, its apply waiting its turn, so it says each member's answer
and an offline one reads offline (da-ahivt). datum.day dials every
member at once and serves any beside them (da_vyivb6v4), as natively: its CLI
runs one process at a time, so a session waiting for one sends BUSYs, in its
handshake too. The first sync after a load, or one asked for, reaches each in 5 s, as
`datum sync` does (da-612uv). Of two pages dialing each other the lower endpoint
id's dial goes on, as natively, once it has reached the other: one still
connecting gives way, since a `datum sync` with no daemon serves nothing and was
refused at every sync (da-jr2gp). A join alone has the page to itself: what
is served meanwhile is refused as busy, and a join refused so (two pages each
joining refuse each other) gives up its turn and tries again, jittered, for 30 s
(da-tqg19).
A page's session refused as busy is no failure there either: the error carries `busy`, and the Sync
logs say «busy here, will sync after» (`web/src/lib/syncLog.ts` holds their words and levels). A CLI process a page's session
waits on gets five idle limits, five minutes, its peer hearing BUSYs meanwhile; past them the session
ends `stalled in round N, <step>: … ops received, … of … applied`, so it frees the turn (da_immyclv1). The
process it gave up on is not cancelled: the database worker runs one process at a time, so it runs
before or after the next session's, never beside it, and an apply that lands late finds what it
brings held already.
A session's line, on every client and in the pane's, names what its applies refused, with the
first one's why, and the ops left waiting, with what the first waits for: a seq of its own endpoint's
(a gap), another endpoint's op its deps name (a dep), or this clock. A refused op counts in the
vector and a waiting one does not, so a round whose ops all wait is asked for again and kept again
by no one, the session ending on «got 0» (da_immyclv1).

A round's apply goes on at the chunk size the session's last round ended at, and
says how far the session is in all, of what the peer's vector holds past this
copy's (da-dwm2y): each round began at 64 ops again, and counted only itself.

The first serve after a bulk import signs its baselines in chunks sized by the
clock, a BUSY after each, so the peer hears from it within its idle timeout
(da-f7mmn). Natively a chunk, signed or applied, holds the session's thread, so
another sends BUSYs while it runs: one fsync stalled past the timeout lost the
session (da_dwsymwem).

A transaction datum opens writes who holds the lock — pid, command, since — to
`<db>.writing` until it lets go, so a write that waits out the lock and does not
spool (above) names its holder, and `sync run` logs its own holds past a second
(`DATUM_SYNC_LONG_HOLD_MS`) with the rows each wrote per table (`db/holder.rs`,
da-hyem1).

### Offline, paused, unsent

A session that failed before it reached the member (the transport's
`Failure::Unreachable`) is recorded as such (`sync_peers.last_error_offline`),
and `sync status` calls the member `offline`, with when it was last seen and
none of the words, which `--json`'s `error` still carries; one that reached it
and then failed is `error`, with them (da-ueb4p).

A dial that fails with a relay configured and no home relay chosen says this copy
has reached no relay and may be the one offline (`unreachable` in the wire crate,
da-bwi3a): iroh chooses one only from a net report that reached a relay.

`sync pause` is this copy's alone (`sync_local.paused_at`): its handshake and
pipe refuse, `sync run` and the page's leader push nothing, and datum.day's root
bar says «sync paused» in every tab until a tap resumes it.

A write warns once a day on stderr (`sync_local.warned_at`) when changes made on
this copy have reached no other live member for over a day, by each one's last
known vector (da-u10rl): another device being off is no reason. Only a member
holding everything counts, so a copy whose only others are filtered readers
never warns, as a lone member never does.

### Keys, the chain and its notices

A copy of the file at another path mints its own key (`sync_local.path`, v44);
two copies found signing with one key are refused by name, and `sync chain
rekey` gives one a new key. Two different ops one endpoint signed at one seq
are both kept, the second in `sync_forks`, sent every session, and every copy
holding both refuses that endpoint from the seq on, whichever it got first
(`Chain::forks`, da-nfzam); a `rekey` signs again with the new key what its
copy signed from there on.

`sig_pq` is reserved for an op's post-quantum signature, inside what `sig`
signs (da-mc16v). An endpoint's own `describe` carrying `sig_pq_key`, and
`sig_pq` itself, publishes its post-quantum key: from that record's seq on,
every op and record of its without `sig_pq` is refused on every copy,
whatever its HLC (`Chain::bare`), and the first stands for good. No build
publishes one or verifies `sig_pq` yet (da-32h26). A grant, a vault key and a
login say how they are sealed, `v` (`SEAL_V`): another is refused, saying to
update datum; a vault bundle's other `v` waits for another build.

Membership is the signed chain (`db/sync/chain.rs`), and there is one mechanism:
a chain with no admin is OPEN — any member invites, expels or renames, and
`invite` on a copy in no chain starts one — and the first `admin add` LOCKS it,
after which those acts take an admin key (passkey or key file). A copy starting
a chain while it holds another endpoint's ops — piped in, or its own old key's —
starts afresh as `chain leave` does, and signs every entry again as its own
(da-1flih), so no joiner applies or refuses them by where its apply was cut.

Removing the last admin takes `--allow-unlock` and reopens it; every copy keeps
a notice of the unlock until `sync chain ack unlock`. The chain keeps the admins
it removed (`removed_admins` in `chain list --json`): on a chain with no admin,
datum.day's «Use login key as admin», under Sync's Manage whenever a tab is signed in, asks the
passkey once and adds it where the assertion is the account's and proves the passkey
kept in this browser or one of them (da-eyxgc); where none names its public key, which
an assertion does not say, it adds the account key that assertion is (`admin add
'{"account":…}'`), and it never makes a passkey (da-3y39q). A notice — a new device, a
new admin, an unlock — not yet acknowledged is a ⚠ in datum.day's root bar, in
every tab, for each database a tab is on: its sync leader reads them with its
setup and carries them in its state (da-8fucg). What came before a copy's own
admission is history it joined into, never a notice: it notes nothing until its
admission applies, and stores what came before acknowledged (da_431qgzkr).

A warning is stored once, shown wherever its question is asked, and cleared in
one place (da-nq07y): the notices, a member's newer schema and changes no other
device has for a day (`Db::sync_unsent`) are each read by both `sync status` and
`datum sync check`, whose findings carry their `domain` (`sync`, as `datum
check`'s carry `entries`, `aliases`, `stats`) and are grouped by it; one `ack`
clears a notice from both.

An op the chain refuses is a notice too, never an integrity warning (da-0c2ne):
one `refused:<endpoint>` per device however many ops, gone once the chain admits
it. `integrity_warnings` holds timeline problems alone, and `check` derives each
finding's domain and category from its source (`Source` in `check.rs`), so a
sync finding cannot print as `integrity_*`.
So is an op whose row this copy does not write (a spec it cannot read, an
attachment whose bytes are not its name's, a following state with no duration):
refused alone, the rest of its batch landing, one `unwritten:<endpoint>` naming
why, and tried again once another build runs the copy (`_meta`
`sync_unwritten_by`, da-xjfol). Whether a row takes an op depends on the ops
beside it, so each op landing on an entry judges that entry's row-refused ops
again with its applied ones, each kept in fold order where the row it and those
kept before it fold to passes the write's check (`by_rows` in `refold.rs`,
da_f98d2jed): two edits valid alone and not together keep the earlier on every
copy, whichever came first. Only the moment's failure aborts the receive, to
be tried again whole: the lock, the disk, memory, the file (`of_the_moment` in
`db/sync.rs`, da-tk8g3).

### Filtered readers

A reader may be FILTERED: its invite's `caps` or a `role` record carries
`fields` (`--fields a,b`, or `--kit K` resolved to that kit's fields) and `of`.
Every member serving it sends only the entries that belong to those fields — an
op's `field`, a spec's being the field it specifies — one line per entry, an
entry that moved in whole, `{"remove": hid}` for one that moved out, and a
`caught_up` mark that answers the `since` it was given; the reader applies with
no gap wait, drops what falls outside, and its vector is its marks
(`sync_caught_up`, v50). `verify` hashes the filtered set on both sides.

A filter may carry a WINDOW and SPECS too (da-nflkk, `--window 1d`, `--specs`;
vividn, 2026-11-11: «set per code, and include the states at the window start as
well»): with no `fields` it is every field's. A window passes an entry whose
time (`at`, else its create time) is at or after its start, back to the hour
(`window_from` in `db/sync/window.rs`, so two copies judging a moment apart agree,
`DATUM_SYNC_TEST_NOW` the tests' clock), and per field the entry that set its
state then (`governing_at`, the oracle `now` reads). It is judged again at each
sync: the reader drops what aged out at every apply, never an entry holding an op
of its own, and a member sends a field's governing entry whole whenever an entry
of that field changed, since a delete can make an older one govern. `--specs`
passes every spec and alias whatever else, and neither is windowed. A windowed
or specs filter's verify sums its rows afresh, reading from the window's start.

A WRITER (da-o5o6m, `--writer`, `role <WHO> writer`; vividn, 2026-11-11: «yes to
writer role, this will also be importnat later for building integrations with
sensors and other streams of data») writes entries (`Chain::allows`) and no
chain record but its own describe and departure (`Chain::acts`), and serves as
a reader does, its own ops alone (`own_alone`): only a full member relays. It
may be filtered as a reader is, and only its filter may name no field
(`--fields ''`): it is sent the chain's records alone, and keeps what it writes.
Its writes are bounded (da-mogvf, vividn, 2026-11-12: «Both limits»,
`db/sync/writer.rs`): only its filter's fields where it names any, a spec of one
of them too (a first log writes its field's spec; the aliases a spec once
carried, which a reader ran as written, are no longer stored or read, so that
bound went with them, da-oklbf),
no alias or other meta entry, and only entries whose create is its own. Every copy's fold refuses the
rest as the chain's refusal, and its own copy refuses them as they are typed.
Its create at the slug of another's entry is one entry with it, and then no
longer its own (da-7piyf, vividn, 2026-12-02: «the merge happens, but you
assume ownership of the data»): its edits of its own row are refused, made
before the merge or after, a member's retime meeting it too, and after either
row moves away. Which rows share a slug is read from the ops held, never from
the rows merged now, so a writer's op names the slug it gives its row.
An agent's code may grant it any entry of its fields (`--any-entry`, da-10145),
its fields still its bound, read from the row its signer saw (`rows`: its `deps`
and its clock, which it writes). So a known limit (da-3g7j5, vividn, 2026-12-02):
where a member moves an entry out of those fields, an edit the agent signs as not
having seen the move is judged by the field it saw and lands, and one setting the
field, dated after the move, moves the entry back. An agent that truly had not
synced the move signs the same op, so no fold can tell them apart. It takes an
any-entry grant and any member's move out of those fields, at any time: the move
need only be claimed unseen, not be concurrent.

### Signing in with a passkey

datum.day signs a tab in to sync with a passkey's WebAuthn PRF output (da-nf1p4,
`signIn` in `web/src/lib/passkey.ts`, salt `chain::ACCOUNT_PRF_SALT`), read from an
assertion, never the create, which an authenticator need not answer. The CLI derives the
account's keys from it (`chain::account_keys`, HKDF-SHA256 with fixed info strings):
`sign`, the Ed25519 account key, and `seal`, for part 2's account record.
A device keeps nothing that signs (da-k04lr, vividn, 2026-11-12: «Passkey per admin
act», reversing da-t1492): `DATUM_ACCOUNT` and the `account` file hold either the PRF
output, which signs, or the kept form `{"key", "seal"}` (`sync account`'s `kept`), which
cannot, the info strings separating `seal` from `sign`. The browser keeps the kept form in
`localStorage` until «Sign out» (`#lib/account.ts`, da-wsx4k, vividn, 2026-11-15: «yes stay
signed in, and add that as the chain's passkey»), so a reload stays signed in, and `run`
sends it to every command; the PRF output it holds only for the act it asked the passkey for
(a sign-in's joins and record, sealing a CLI's login, an approval), never stored. Beside it,
by account key, it keeps the sign-in passkey's public key, which only its create says. What
is stored anything on the origin could have written, so the key is an admin only once this
tab has PROVEN it (`provenPasskey`, in memory): by its create, or an assertion it made since
the tab loaded, the sign-in's or an approval's (`heard`), a locked chain's «Add admin»
checking its approval against the key before the record is written (`syncAct`'s `expect`)
and an open chain's asking one (vremya's review). Proven, the kept form it sends names it as
`passkey`, so a genesis signed in lists the account key and that passkey as its admins, and
«Add admin» signed in registers it, no second credential. A browser the passkey was synced
to finds it among the chains' passkey admins by this tab's sign-in assertion (`recognise`
in `#lib/sync.ts`), never a stored one; one made before offers once, after a sign-in, to
make one passkey for both, which `admin add` of a passkey naming its new `account` gives each of
the old account's chains in one approval. A genesis goes with the chain's first invite as
one approval; `sign_all` signs a locked chain's acts
with the account key only with the PRF output in hand (`account_admin`), and otherwise
stops at the approve link, naming the act and the chain. The page's approval
(`approveAs` in `#lib/passkey.ts`) asks the passkey once with the PRF extension too, and
sends `<account sig>.<WebAuthn code>` (hidden `sync account --approve <LINK>` makes the
first); a code may hold several signatures joined by `.`, and the CLI keeps the one an
admin verifies (`chain::pick_approval`), in `sync approve`, a pasted code and `db restore
--approval-code`. So datum.day's purge and restore dialogs offer the account's chain's
order as one its passkey approves (`pageSigns` in `#lib/dbio.ts`).
A device of the account joins with no invite from anyone: `sync account --invite
<CHAIN>` (hidden) signs an `invite` with the account key and carries it in the secret it
redeems, `<secret>.<base64url record>` (`chain::carry_invite`), and a member's
`sync_admit` writes the carried invite as its own op when it lacks it (the chain takes it
only as an admin's) and then admits. Its secret goes to every member the joiner dials, so
the invite names its `redeemer`, the endpoint that signed in, and every copy refuses an
admit of it for any other, using nothing (da-3bkpl); a member before that admits by the
secret alone, which the fold refuses once it updates. The page builds the ticket
with the members' addresses (`accountJoin` in `#lib/sync.ts`) and joins as any pending
join does (da-4qpwf). Which chains and members: the account record.

The account record (da-rnxp4, `db/sync/account.rs`) is a pkarr packet under the
account key, published to two pkarr relays (da-7rvvleun, `account::pkarr_relays`): datum's
own, `https://pkarr.datum.day/pkarr`, and n0's, `https://dns.iroh.link/pkarr`, each best
effort, one taking it enough; read from both, the newest the account signed winning, so
either down or lapsed loses nothing. `DATUM_SYNC_PKARR` (in a test, a relay override: see `web/tests/prodlevers.test.mjs`)
replaces the list: `URL[#days],…`, the days each keeps a packet, 7 where unsaid. One TXT record `_datum`, AES-256-GCM under `seal`, listing each of
the account's chains, its database's name, up to three members' endpoint ids (this copy
first, then the most recently seen; full members alone, since a joiner sends its secret to
each, da-omsdk) and the relay when not n0's. The CLI builds, signs
and opens it (hidden `sync account --record [--relay] [--with <HEX>]` and `--read
<HEX>`), so the account's secret never leaves it; the page only GETs and PUTs the bytes
(`syncAccountRecord` in `#lib/sync.ts`), at sign-in and after each approval: it signs
with the account key, so only while the passkey's answer is in hand (da-k04lr). A relay
keeps a packet a while past the time it was signed at, a year on ours (vividn, 2026-12-09:
«cap it to a year»), 7 days on n0's, and a PUT of the same bytes keeps that time
(iroh-dns-server's `eviction`, measured on n0's relay, da-6vmak), so only signing again
keeps the record: a signed-in tab reads when it lapses on the last relay holding it
(`recordLapses`, no passkey), and within 2 days of that the Sync widget says when, with a button that asks
the passkey once and signs it again; with none on the relay and a chain here whose admins
include the account, it says a device signing in won't find them, the same button
publishing it. Nothing asks unpressed. Natively (da-j4e60), `sync login` signs it again
with the PRF output in hand, and `sync daemon run` daily, as it starts and a day after
(`RENEW_EVERY`), where `DATUM_ACCOUNT` holds a PRF output; a kept form signs nothing, so
there it reads the relay alone, as `sync status` does, saying when the list lapses and that
the passkey renews it (`renew_record` in `commands/sync.rs`, the hidden `sync account --renew`;
the relay by `curl`, as `datum upgrade` fetches). A publish is what this install holds united with what the
record held, so a device with none of its own publishes nothing. A packet's DNS part is
1000 bytes: over it each chain keeps fewer members, down to one, and past one each
(about ten chains) `--record` is refused, naming the most. Version 2 of the record gives each chain its vault's
store and how many pages its device list takes (da_buol0ko5, docs/sync-vault.md §1.8): each page is a
packet of its own, TXT `_devices`, under a key HKDF derives from the PRF and the chain, sealed under
`seal`; `--record` prints them as `pages`, put before the record, `--read` names them with the PRF
in hand, and `--devices` opens them onto the pending join, which `sync status` shows. With `DATUM_ACCOUNT`'s PRF output, the joining
copy reads the chain's vault too, through the account door a full member's push puts (da_ir81dq4s,
`chain/account_door.rs`), and admits itself, a full member, by an `admit` the account key signs where it is one
of the chain's admins (da_6t1l0ltg, `chain/account_admit.rs`); it signs nothing before. Admitted, it signs the
record and pages again, keeping the devices the relays' pages list that it has not heard of, and refusing where a
page was not read (da_q2f4gdiq). `--read` lists the chains no
database here holds or is joining, each into a grant's `free_name`. Not yet: the
mainline DHT (a new dependency, da-le3ee), and a record past the limit (da-c7cpm).

Signing out is `layout/SignOut.svelte`'s, unfolded by «Sign out» at the top of the Sync tab
(da_2k5n0l1i, da_k4l1qvkr): signed out syncs nothing, so both ways out leave each chain the account is an admin of
(`chain leave`), keeping the data or deleting those databases, never one in no such chain; what would be lost
is `sync status --json`'s `unheld`, the entries no other live full member's last vector, nor the vault's, holds. A database whose sync state can't be
read is named as that, by the sign-out and the factory reset alike, never as local or not synced (da_a4w01ldx).

`datum sync login` (da-mzqs4) signs a CLI in with no browser of its own: it binds an
endpoint under the install's device key on ALPN `datum/login/1` (`bind_login` in the wire
crate), prints and opens where it can a link, `https://datum.day/sync/login#<Login>` (its
address and a one-time nonce, base32 JSON), and waits up to 15 minutes. On any device the
page asks first (the Sync widget's «Sign in a datum CLI?»), signs in, has its CLI seal the
PRF output and the nonce to the device key the link names (hidden `sync account --seal
<LINK>`, `chain::seal_login`, a grant's seal), and sends it over the relay from an endpoint
of the moment (`login` in the wire crate's `web`). The CLI answers every message: one
sealed to another key or naming another nonce is refused, and the page told, and it waits
on. Taken, it reads the account record from the pkarr relay over the same endpoint
(`DATUM_SYNC_PKARR`, else ours and n0's, the newest) and joins each chain it lists as a grant is joined, with
an invite the account signs, and keeps the kept form, never the PRF output, in `account`
in the data directory, beside `device_key`, mode 0600, which `account()` reads when
`DATUM_ACCOUNT` is unset (da-k04lr). A PRF output kept there by an older datum is
rewritten to the kept form whenever it is read, and by `sync daemon run` as it starts,
which `datum upgrade` restarts it to. `datum sync logout` removes the file; `sync status`
names the account (`this.account`).

### Expel, unjoin and purge

The command is `expel`, and its flags say how far it goes (da-zfss8, which cut
`sync chain unjoin` and `wipe`, as da-n0uj1.1 did `revoke` and `revert`, with no
alias); the chain records keep their types, `revoke`, `purge` and `erase`, on every
copy and on the wire. `sync chain expel <WHO>` writes a `revoke`: the device stops
syncing, keeping its copy, and what it wrote stays. An agent's label names its
standing: a plain expel writes one `revoke_standing` naming each of its sessions to
its head here, and a code no copy has restored yet is the same record, naming none
(da-vffi4; docs/sync-vault.md §4.2). `--unjoin` (da-ry11c; `chain
purge <WHO>` is refused naming it) previews, and with `--yes` writes a `purge` record:
every copy refuses every op that endpoint signed and folds its entries again
without them — what it made goes, its edits and deletes are undone — and expels
it. The record says the seq its records stand to, as a `revoke` does; its
`vault_grant`s are held to it (da_7qwl86wl). There is no unpurge: a fresh invite brings it back (below), though an old
chain's `unpurge` record still folds as it did.

`sync chain expel <WHO> --wipe` (da-n0uj1.6) asks the device to delete its own copy,
then expels it: with `--yes` an `erase` record, an admin act that revokes it at
its HLC (no copy wipes itself: `leave`). Each member that writes dials it while
it is `wiping` (`Db::sync_wiping`), its `Hello` carrying the chain's records,
and a member it dials refuses it with them (`Reply::Wipe`, to a dialer that
`obeys`). The device checks them as any records (`Chain::load_with`) and, once
its own fold holds the order, deletes all it holds as `db purge` does
(`Db::sync_wipe_obey`), saying so (`Why::Wiped`, or `true`); the member that
heard it writes `erased`, a member's message as a grant is, and the grid shows
`wiped`. The limit is said wherever it is ordered: a device that never comes
back is never made to delete anything, and until it obeys it is an expel. It
obeys at the handshake, before any op moves, so what it wrote since it last
synced goes with its copy, and the command says so.
`--unjoin --wipe` is both, a `purge` then an `erase` under one approval (`sign_all`),
every check before the first: what it wrote goes from every other copy, and its own
copy goes when it obeys.
datum.day neither carries an order nor obeys one yet (its store keeps the
wire's defaults).

`sync chain purge --data | --all` (da-qzrj9) is the chain-wide hard purge (`db
purge --chain` is `--data`, parsed to the same command, da-2bb7z), an admin act
any member orders in an open chain: a `wipe` record each copy carries out as it
comes to hold it, offline a year or not — every entry op before it scrubbed to a
stub (`applied` = 3: its endpoint, seq and HLC, so no vector waits on a gap and
no seq is signed twice), every entry, history, undo step, warning and stats
cache row gone — a change spooled before it too, which its drain drops and says
so (da-59hwx), or drained before the order came signs again with the HLC it was
queued at (`queued`), which the wipe compares (da-m6c4j); a build before that
reads `hlc` alone and keeps such an op, so its rows differ from a newer copy's
(`verify MISMATCH`, `sync check` clean on both) until the next wipe, updating or
not (da-371m8); such a build is schema 61 or older, under the sync floor, so no
current copy sends it an entry op, and only one that took the op before the floor
rose holds it (da_aw4ij9p8) — and a sender's `{"purged": …}` line after the order filling the
gaps of a copy behind, below an op it holds of that device or up to the highest seq
a held op made after an order, a purge's or a chain restore's, names in its `deps`, where
the chain allows it: those name every member's scrubbed ops, and a copy joining after
it held none of a member that wrote nothing since, or later than its round goes, and waited
for good (da-vvwzl, da_t1l3aj6d). What that line fills
is the device's PURGE FLOOR (`purge_floors`, `db/sync/purge_floor.rs`, da-ub1p8), one row however many
seqs: every seq up to it that no row holds was taken, its vector reading the floor as held,
so a copy joining a chain with wipes in its past writes no row a scrubbed op. It is
provisional as a stub is, its seqs asked for and a signed op arriving at one applied or
scrubbed. A member's stubs fold into a settled purge floor, a newcomer's into a provisional one, once every live member's last
vector here is past them (vividn, 2026-12-07: «remove old purges eventually once all non
revoked members are past the purge»), one whose vector it never heard holding them all
back, and the device's highest row stays. `--all` dissolves the chain: the fold takes no record
after it, a copy holding it serves only records and stubs and says «in no sync
chain», and keeps its key and records to pass the order on until an invite or
join starts it afresh. A copy carrying the order out then removes its pre-migration
snapshots and rewrites the file, owed (`_meta` `sync_after_wipe`, in the wipe's
transaction) until that succeeds, so a failure or a kill after the wipe commits is
made good at the next open (da_9ro3w1bc).

The ordering copy writes a backup, `<db>.purge-<time>.jsonl.gz`, before it
purges, and every other copy it reaches one of its own, as a restore's does
(below; da-acwey, vividn: «every member keeps one»). A passkey's order is
written by `sync approve` (datum.day's), which writes the backup then, and
datum.day keeps it in OPFS (da-459uh). The order is the approving copy's: an
approve link opened on another device (`/sync/approve`) backs up what that
device holds, and the copy that asked keeps its own as it receives the order.
The CLI's order, approved elsewhere and finished with Enter, keeps the backup
it wrote before asking (da-xc321).

`db restore <B> --hard --chain` (da-ncmmj) is that `--data` order and then the
backup written on the ordering copy as new ops, signed after it, so every copy
holds exactly the backup once it syncs; plain `--hard` on a chained copy is
refused, naming `--chain` and `--leave` (this copy alone). In a locked chain its
order is an admin's to sign, and its stdin can be the backup: so `--dry-run
--json` names the order as `approve`, an approve link, and the run takes it back
signed (`--approve-link`, `--approval-code`), refusing any but this chain's
restore order — datum.day's passkey (da-sd7xt).

Its order says `restore`. Every other copy a restore's or a purge's order
reaches writes what it held first, `<db>.wiped-<the wipe's HLC>.jsonl` beside it
(`keep_what_was_here`, da-uk23v, da-acwey): an entry made offline before the
wipe is dropped as it syncs, and not lost. A `wipe` notice names the file and
`db restore <it> --merge`, which brings it back, until `sync chain ack`, saying
«purged» or «restored to a backup»; datum.day keeps the file in OPFS. A later
wipe leaves an earlier one's file.

### Upgrading together: the pin and the ask

A chain's `pin {version}` record (`datum sync pin <VERSION> | unpin`, an admin
act; da-w8zp5) is the version no member's `datum upgrade` goes past: a plain
one, the daily timer's or a follow, goes as far as the lowest pin of the
install's databases, `--to` past it is refused, and a copy past it stays (a pin
moves no copy back). Another member's pin refuses an upgrade past it, plain or
`--to`, naming the pin and who set it (da-kf328): `--force-upgrade` unpins each
pinned chain, upgrades, and writes each an ask, and `--leave-behind` upgrades
this copy alone, a copy held at the pin told once per build of a member past it
as it follows. The daily timer's unit runs the hidden `upgrade --daily`, which
holds at another member's pin as at this copy's own, exit 0 and a line; any
upgrade writes a unit from before it again with the flag. Its `upgrade {datum}` record (`datum sync chain upgrade`,
a member's message) asks every member to upgrade now. After a bare `sync`, and
in `sync run` as a chain record comes or once a minute, a copy behind the ask's
version, or below a member's sync floor, runs `datum upgrade` itself
(`commands/sync_upgrade.rs`), once per reason (`_meta` `upgrade_tried`), a floor
before an ask, so an ask no release meets hides no floor (da_912lnrcc); one
`datum install` did not set up warns. `sync status` shows the pin and who has
followed, by the build each member last said in a handshake
(`DATUM_SYNC_TEST_BUILD` says another, the tests'). A build before them holds
both records and refuses them, as any record it cannot read.

### Leaving, joining and rejoining

A copy belongs to one chain — its apply refuses another chain's records
(da-d8ort). `chain leave` leaves it from any chain: its ops, peers and notices
go, its entries stay — signed again as baselines on the next sync — and it takes
a new endpoint key, being a new device now. `db purge` on a chained copy takes
`--leave`, that departure and then the wipe, `--chain` (above), or `--rejoin`
(da-qjxfx), and with none is refused naming the three, as `restore --hard` is
(da-n0zx1). `--rejoin`: the wipe keeps `sync_local`, `sync_peers` and
`sync_notices`, the relaying members become the copies it is joining through,
and `_meta` `sync_rejoin` holds the highest seq its key signed, which `own_head`
counts as signed until its ops are back — so it takes them back and serves a
member's vector without reading itself as a copy sharing its key, and signs
nothing meanwhile. Refused while a change made here has reached no member.

A copy a newer datum migrated past its chain (an upgrade by mistake, the chain
staying behind) comes back by `sync chain reenter`, run by the chain's datum,
never by a down migration (da-vcu8a, vividn, 2026-11-06): those run in tests,
and nothing checks that they keep data. The newer file is kept whole beside
it (`<db>.reentered-from-v<N>-<time>.bak`, its log checkpointed in), a fresh
copy at this datum's schema keeps what `--rejoin` keeps and refetches the
chain, and the ops it signed that no member held, by their last vectors, wait
in its spool, its own deps dropped, to land as this copy's next once its own
are back, as any spooled change does. Until the chain's records are back,
every seq the key signed counts as signed (`sync_rejoin` with `reentry`), so a
member holding more than its vector said is no second copy of the key; then
the mark goes, and a replayed op the refetch brought back itself (its
endpoint, seq and HLC held) lands nothing. What this datum cannot hold (a chain
record, an op kind, an effect, a column or a value it does not read) is
named in what it prints and stays in the backup alone, as do the entries no
op covers yet. That file is never pruned, and a purge removes it as it does
the snapshots. It runs only when asked; the newer-schema refusal of a chained
file names it.

A join is kept, not waited on (da-4qpwf, vividn, 2026-11-10: «It should just add the keys
and be done»): `chain join` checks the copy may join, stores the ticket as the database's
pending join (`_meta` `sync_join`, one per database, the newer replacing the older,
`Db::sync_join_hold`), and tries it once, five seconds an address. A member reached admits
and syncs as before; otherwise, wherever a retry may change it (`join_kept`: none reached,
or a member not holding the invite yet, paused, busy, whatever the order of the ticket's
addresses), it says what a member answered and «Joined: syncing starts when <inviter> or
another device in the chain is online», exits 0, and `sync run`, the daemon (which counts such a
database as chained), a bare `sync` and datum.day's leader (`redeemPending`, at its pull)
redeem it once one answers. The handshake recording the member that admitted it ends it.
A member's refusal no retry changes (used, expired, an invite past its time, the inviter
itself not holding it, `Disowned`; `retries` in the wire crate) is kept on the join and ends its retries, except that «invite already used» after an
attempt gave way once it reached a member (da-gvia0, da-vj3ly), which may have been admitted
before it closed, dials the ticket's addresses plainly first: the mark is the join's `gave_way`
(`Store::mark_gave_way`), so a restart keeps it (da-6ziyj), and `DATUM_SYNC_TEST_GIVE_WAY=1`
gives way once on demand. Refused, `sync status` says «could not
join …: ask <inviter> for a new link». `sync status` and `chain list --json` show it as
`pending_join`, never its ticket; the hidden `sync pending-join` is the page's store for it.
On datum.day each redeem that fails is one line of the sync log, whom it dialed, the addresses
tried («no relay» where one names none) and why it failed (`Store::tried`), and a bare `sync`
says the last (da_darmwrph). A member the account record names on n0's relays is an id alone,
found by discovery, whose relay the page dials with no trailing dot (`Undotted`), as WebKit needs.
A bare `chain invite` and datum.day's links last 7 days by default.

Redeeming another chain's invite leaves on its own only a copy holding nothing
but its own data (no other live member, no other endpoint's op), keeping its
key.

An expelled device rejoins by a fresh invite to its chain: the `admit` of a listed
endpoint RE-ADMITS it, clearing the revoke, so what it made while out folds in
(da-j8c4l) — and an unjoin too, so an unjoined device rejoins as at a first
connection, every op it made folding back in (da-q4rau).

`chain list` leaves an expelled, unjoined or departed member out and counts it,
and `status` an expelled or unjoined one, a departed one having no row there at
all (`--show-revoked` shows them, `--json` always carries them), as bare `sync`
and datum.day's sync widget do: the chain's record of it stays (da-73gyz).

A first sync carries the inviter's chain records after its history, so a join
cut short (a reload, a lost connection) leaves the joiner in no chain holding
part of it, or none (`sync_peers.redeemed_at`, da-38eye): `sync chain list` /
`status` then name the copy it is JOINING through, which counts as its peer, and
bare `sync` or datum.day's leader resumes there (da-idw54).
Where both handshakes say `leads`, a redeemer is sent the chain's records before
the first round and holds them (`lead` in the wire crate, da_baqj2fba), so its
device list and its own admission show within seconds. Every record held folds into
the chain at once, whatever op before it is missing (`fold_ahead` in `db/sync/admitting.rs`,
da_yxjrlgek): membership reads only the set of records. So a joiner is a member,
its status saying so, before the first entry applies, and entries are judged by
the whole chain. Such a record stays `applied = 0`, named in `_meta`
`sync_records_ahead`, until its endpoint's ops before it are here, so no vector
claims the history missing; once folded it stays so, though this clock is set back.
A record heard later can take an admission back (its inviter was a reader already):
the applied entry ops of an endpoint in no membership are then refused, but never a
copy's own, whose admission may be on its way. Only one dated past `MAX_CLOCK_AHEAD` waits, for this
clock: meanwhile `sync status` says «waiting for a device to admit this one»
(`this.admitting`), and the copy's own `rename` is kept in `_meta`
`sync_describe_waits`, written as its `describe` by the apply that admits it.

### Admission by the dialer's records

A member admitted since the serving copy last synced is no member of the chain
as that copy holds it (da-2u95o). Asked (`Reply::Prove`, to a dialer whose
`Hello` says it `proves`), the dialer sends its chain's records, and is admitted
when they make it a member: folded with the server's own (`Chain::load_with`),
each signed by its endpoint, and two kinds not read: a genesis, and a record of
an endpoint the server holds as revoked, which only that endpoint's clock dates
before its revoke. A member's are not kept, since the session brings every op
the server lacks.

A reader brings none but its own, so its records are kept (da-91wab), folded past
whatever entry op of the inviter's the server lacks (above). The server serves by
the chain all the records held make (`Chain::served`: the handshake, a reader's filter
in what it is sent and in the verify, `sync status`), one held for its clock
(`MAX_CLOCK_AHEAD`) too, while which ops apply stays with the records folded,
so a member's admission dated far ahead opens a session before it applies and a
held revoke stops one (da-zo8ak): no hole, since a member is trusted to admit.

The records a dialer proves itself by, and its `Hello`, are read to 1 MiB
(`MAX_RECORDS`), a stranger's bound; every other records frame, and the hello
of a live member of the acceptor's chain (`Store::admitted`, a wipe order's),
to 64 MiB (`MAX_FRAME`, da_spjeo5t4). The records grow with an agent's
sessions, each its claim, with no `deps` and no member's admit (§4.2 of
sync-vault.md): about 680 sessions fill a mebibyte, so a long-standing member
past that proves itself to no copy that has not synced since.

A dialer still refused is told so by name, with what fixes it: sync the refusing
copy with the copy that invited the other. datum.day's store does the same
through the hidden `sync pipe records` and `sync handshake --records`.

### Grants: a device joins with no ticket carried

`datum --db X sync chain invite <DEVICE> [--reader] [--as <NAME>]` (da-n0uj1.4;
`sync grant` until da-p76eu, no alias) returns at once where a bare `chain
invite` serves until redeemed: it writes an invite in X's chain, as a bare one
does, and its join link in a
`grant {to, eph, sealed}` record of another chain this install shares with the
device (the carrier): sealed to the device's key (X25519 of the Ed25519 keys,
AES-256-GCM, `chain::seal_grant`), so only it opens it, and relayed by every
member, so it waits for a device that is offline (default `--expires 7d`). A
grant is a message, written by any live member that is no reader, unsigned by
an admin even in a locked carrier. The device, after a bare `sync` of the
carrier, whichever session failed (da-ogje9), or on a `sync run` tick that brought a chain record, opens each grant
to it that no live copy of its own came into that chain by (its admission's
`via` is the grant's invite, so an expelled copy, never told, is admitted
again), and runs `chain join` in a
process of its own, the link on stdin, into `--as` or the granter's database
name; where that name holds data or another chain, `<name>-2` and on, never
touching it. An expired grant is said and joins nothing: invite again. `expel`
takes a member's device key prefix too.
A ticket lists the members its maker knew, and `--like` makes each before any
device has joined, so it names the granter alone. So a member admitted by a
grant, once its `sync run` serves that chain, writes its address once in the
carrier (`chain::seal_where`, one more `grant` record, to no device, a build
before it reads nothing of it), keyed by the chain's id alone so no other device
of the carrier reads it, and a device redeeming a grant of that chain dials
those after the ticket's: it joins with the granter off (da-kvp9q). A carrier's
own endpoints cannot admit it: each database has its own key.
datum.day's sync widget draws `sync grid` with a dropdown per cell and
«invite like…» per column (da-n0uj1.7); its CLI makes no ticket, so there a
grant seals the one the sync worker made for an invite `sync new-invite`
wrote (hidden `--ticket`, `--invite`, refused unless the ticket's secret is
that invite's), and `chain invite --like --defer` makes none, printing those
left for the page to make.

A grant not yet taken shows in `sync status` and `sync grid`, words and `--json`,
as far as each copy can read it (da-pofki, `seen` in `sync_grant.rs`). The record
carries it sealed twice, to the device and to the device that wrote it (`own_eph`,
`own_sealed`: no ticket), and its `expires` in the clear: so the receiver and the
granter say what of, whose, since when and until when; any other member of the
carrier says only that a sealed grant is there until `expires`, not what of or
whether it was taken; and none names the chain. Status shows it on the carrier's
database and the granted one, the grid in that chain's column, one no copy here
holds drawn for it (`held: false`), and a sealed one under the grid. The last grant
of a chain to a device speaks for the earlier; the granter knows it taken when its
copy holds the admission. An expired one says so until another replaces it: a
chain record stays for good. `sync status` opens the install's other databases
only when this chain holds a grant or an unused invite, and datum.day's reads,
one a sync, pass the hidden `--no-grants`: its grants are the grid's.

`datum --db X sync chain invite --like SRC [--devices <D>,…]` (da-n0uj1.5,
da-pvax0; `chain copy --from`, then `sync grant --like`, until each was cut, no
alias) is a
grant per device live in SRC's chain (or each `--devices` names), with the role
it has there; a filtered reader is said and left, its fields being SRC's. X in
no chain first starts one whose `genesis` takes SRC's admins, signed by one of
them. X in a chain takes grants only for the devices it lacks, signed by its
own admin (an `--admin-key` of another is refused before anything is written),
and never a second genesis. A passkey approves them ONCE (da-7bjai): the
genesis and every invite are one batch, whose approve link carries each record's
canonical JSON as text; the admin signs the digest of the list of their digests
(`chain::batch`), and each record carries that list as `batch` beside the `sig`,
so the fold takes a record only as the list names it (`approved` in
`chain.rs`). A key file still signs each record. `sync approve` writes a batch
link's records, a genesis first into a database in no chain.

### The command tree

The tree: `sync`, `status`, `grid` (every device against every chain this
install's databases are in, by device key and chain id, read only, da-n0uj1.3),
`pause | resume`, `diff <WHO>`, `refold`, `chain
invite [<DEVICE> | --like <DB>]` (below) `| join | leave | list | rename | expel [--unjoin] [--wipe] | ack | rekey`,
`admin list | add | remove`, `--auto | --no-auto` (`daemon install | uninstall`, da-tsna7), `daemon status` (a systemd
user unit / launchd agent running the hidden `sync daemon run`, which is `sync
run` for every chained db `known_dbs` lists; it and a backup timer name datum by
the link it was run through where one reaches it, so an upgrade that moves the link
and deletes the old version leaves them starting, and `status` says a binary that
is gone or is not this datum (da-tmmzh); only a link no one but this user and root
can change, each link on the way and the directories above owned by them and not
group- or other-writable unless sticky (a group may write that is this user's
alone, with no ACL, da-y30od), and otherwise the file, `status` saying
which and why (da-d1uhd); a copy's first `chain invite` /
`join` keeps a db opened by path in the registry under its absolute path, so
the daemon finds it too (da-zrl7n), and installs it unless
`DATUM_SYNC_NO_DAEMON=1`, and `datum install` and `datum upgrade` restart it onto a new binary; a `join`
installs it as it keeps the join and holds `<db>.joining` locked for its life, so the
daemon leaves that database alone until the `join` ends or is killed, and
then finishes a first sync cut short; an `invite` holds the same lock, so a
joiner is served by the `invite` that shows it and not by the daemon — whose
thread already serving the database steps aside on its next tick, da-8sah2, and a foreground `sync run` unbinds
until it ends, da-x5ynh; the
`invite` serves every member meanwhile, as the daemon would, da-dwm2y — and
a second `join` or `invite` on the database is refused while it is held,
da-apd52; a chained copy with none says so in `sync status`, da-qr7gz).

### Diagnosing a mismatch

A mismatch is diagnosed natively (da-n0ruf, `db/sync/diagnose.rs`). `datum sync
check` (`check`'s sync checker, run by no other, da-pxxbs) reads every row against its ops: an entry
whose applied ops fold to a row this copy lacks (`sync_orphan_ops`, an error:
what `db restore --hard` left before it dropped the ops too, da-95y4o), a row
that is not what its ops fold to (`sync_stale_row`, an error: `derived` as
storage writes it, which derives `verb` and `content_hash` itself, and the
`conflicts` column), each with its columns and both values, an entry whose ops
fold to no row storage takes (`sync_unfoldable`, an error naming it and why,
which the check reads on past), a row merged into another with rows merged into
it (`sync_chained_merge`, an error: a survivor reads its merged rows one step down,
and every merge points a row and what it supersedes at one survivor, da-rglep, so
it is a bug in datum), and in a chain a row no op covers (`sync_no_op`,
a warning: the next sync signs it). `datum sync refold` writes each stale row
again from its ops and signs none, so a correct copy is unchanged; orphans it
leaves as found, and `datum sync check --fix` deletes each (da-53whj): its row
written again from its ops and deleted as `datum delete` does, so the signed
`delete` syncs and every copy, one holding the row included, folds the entry
to the same tombstone. One whose identity a live entry holds (a slug logged
again, as a re-import does) it writes again from its ops and signs nothing
(da-t5kxx): merged with that entry, as every copy holding both holds them, since
a delete would take the live entry too. A refold
stays manual, since a row a write left without its op holds
the newer data and loses it: `--dry-run` names each row it would write, every
column old → new, and writes nothing (da-g8wj9).

A copy does the same when its rows were folded under an older fold rule
(da-sqpjt): `FOLD_RULE` in `db/sync.rs`, stamped in `_meta` `fold_rule` and
bumped by any change to what the same ops fold to, schema change or not —
`the_fold_rule_is_fingerprinted` fails on a change to that code until it is
bumped or recorded as none. A copy on the current rule reads one row. The
refold goes by hid, 256 rows a transaction, each stamping how far it got
(`<rule>:<hid>`), and never before the person's command (da_c0irki57): the CLI
runs two of those chunks after the command has answered, quietly, the next
command going on from the mark (`Db::refold_for_rule`,
`REFOLD_AFTER_A_COMMAND`). A row not yet refolded is what the copy showed before
the upgrade; what compares it with another copy (the state hashes, `sync_digest`,
`datum sync check`) refolds the rest first. A failure is said once, as it is
stamped. A build older than the stamp does not fold back, but each row it writes
lowers the stamp to its rule (a trigger of its connection's, so a daemon or REPL
opened before the newer build stamped too), and the newer build's next command
refolds (da-w13ei). From a numbered stamp it reads only the rows a rule can
reach (`CANDIDATES` in `db/sync/diagnose.rs`: superseded or superseding, more
than one create, a restore, a slug another hid's ops hold), its marks saying so
(`_meta` `fold_rule_narrow`) so a resumed pass stays narrow, and
`the_refold_candidates_are_reviewed` fails on a bump until the bump is read against
them; an unstamped copy reads every row (da-iy7q3ir1).

`datum sync diff <WHO>` asks one member over a second ALPN, `datum/sync-diff/1`,
which `serve` answers after the same handshake and a copy before it refuses:
state hashes, then a hash per row by hid, then for each hid that differs the row
and the ops each side holds (the hidden `sync pipe digest` / `held`, which are
datum.day's store too). It applies nothing on either side and records no
session. The sync tests' `converged` asserts `sync check` clean, so every
scenario that converges is its control.

### The wire crate and datum.day

The session itself is `crates/datum-sync-wire`, generic over a `Store`, and the
handshake's storage side — members, invites, admission — is datum-core's, so
datum.day syncs too: `web/src/lib/sync.worker.ts` runs the wire crate built for
wasm32-unknown-unknown (relay-only iroh) with the CLI as its store (hidden `sync
handshake` / `new-invite` / `endpoint-key` / `record-session`), and
`#lib/sync.ts` elects ONE tab per database to run the endpoint by a Web Lock
(`datum-sync:<db>`), which pushes on every tab's writes (`onAnyChange`).

A session is its copy's only while the file's endpoint key is the one it began
with (da-otz0d): a `db purge --leave`, `chain leave` or `chain rekey` under an
open session makes the file another copy, in no chain, which took the peer's
whole chain at the next round as a copy joining does. So core's `endpoint()`,
where what a session writes learns who this copy is, inside the transaction it
writes in, fails and mints nothing once the key is not the one the session bound
(`Db::sync_session_as`): datum-sync's `bind` binds a native session, and
datum.day's store runs each command as the hidden `sync --as <ENDPOINT> …`.
There too a session's file is at the schema its build writes (da-1tnup): once a
newer datum has migrated it, the session and `sync run` stop naming both
versions, and `sync daemon run` exits, for its unit to start the installed
binary.

`web/tests/sync*.test.mjs` run on a pinned local `iroh-relay`.
