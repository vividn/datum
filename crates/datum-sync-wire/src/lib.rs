//! Easy Sync's session protocol (da-rugg8, split from storage in da-6kpj5):
//! two copies of a database sync over a QUIC connection. The merge is
//! datum-core's; this crate moves the ops, over a [`Store`] that holds them
//! — `datum-sync`'s over `Db` natively, the CLI's in datum.day's sync worker
//! (`web`). It builds for wasm32-unknown-unknown, where iroh is relay-only.
//!
//! - **Endpoint.** The iroh endpoint's key IS the db's endpoint key, so the
//!   iroh endpoint id is the `endpoint` every op of this copy carries. ALPN
//!   `datum/sync/2`, and a [`Net`]: n0's relays and discovery, one relay of
//!   the caller's (`DATUM_SYNC_RELAY`, the tests' local one), or natively
//!   one bound address with neither (`DATUM_SYNC_BIND`).
//! - **Wire.** One bidirectional stream of frames, each a big-endian u32
//!   length and its bytes. The dialer sends a [`Hello`], the acceptor a
//!   [`Reply`], each after the store's [`Store::handshake`] has admitted the
//!   other. An acceptor that has not heard of the dialer asks first for its
//!   chain's records ([`Reply::Prove`]), and admits it if they make it a
//!   member (da-2u95o). Then rounds: each side sends its version vector, then the ops
//!   the other lacks, one frame each, and an empty frame, and applies what
//!   came — until a round in which neither vector moved. Where both
//!   handshakes say `asks`, the vector goes as an [`Ask`], naming beside it
//!   the seqs held only provisionally, whose signed ops come too
//!   (da-x5k3x); a copy before it is sent and sends the vector alone, and
//!   is sent by vector, as before. A round carries at
//!   most a [`ROUND`] of ops, the lowest by HLC, so a big catch-up moves in
//!   rounds that each apply before the next is sent (da-ymgiv). A copy that
//!   applied a full round it mostly held already, another session's, sends
//!   [`END`] for its next vector, and both sides end there (da-3l8ay). Last
//!   the verify hashes, the dialer's first, and the dialer closes.
//! - **Kept.** Two copies whose handshakes both say `keeps` leave the
//!   connection open once the session ends (da-3jcth): the next session
//!   either one runs with the other is a new stream on it, the same frames
//!   as above, until no session has run on it for [`KEEP`]. A copy before
//!   it closes after one session, and the next dials afresh.
//! - **Diff.** ALPN `datum/sync-diff/1` (da-n0ruf), which a copy before it
//!   refuses: after the same handshake the dialer sends its state hash and
//!   the acceptor its [`Digest`], or null when the hashes agree; then the
//!   dialer the hids that differ and the acceptor what it holds of each
//!   ([`Store::held`]). No op moves, and no session is recorded.
//! - **Record.** Every session this copy dials, and every one it serves past
//!   the handshake, is recorded as it ends — the peer's vector, the verify,
//!   or the error it failed with — for `datum sync status` (da-rcb5m).
//! - **Wipe.** A copy the chain ordered to delete itself (da-n0uj1.6) is
//!   expelled, and dialed still by each member that writes, its [`Hello`]
//!   carrying the chain's records ([`Store::wipe_order`]); dialing a member,
//!   it is refused with them ([`Reply::Wipe`]) if it said it `obeys`. It
//!   checks them as any records ([`Store::wipe`]), and once its own fold
//!   takes the order it deletes itself and says so: [`Why::Wiped`] to a
//!   member that dialed it, `true` to one it dialed, which records it
//!   ([`Store::wiped`]). A Hello's records are the reason it is read to
//!   [`MAX_RECORDS`], as a reply is.
//! - **Members.** Each side says in its handshake where it last saw the
//!   chain's members, and the other keeps what it lacks once the session
//!   has synced (da-fly3f): two copies one inviter admitted have never
//!   dialed each other, and this is how each learns where the other is.
//! - **Progress.** A session fails only when no frame has moved either way
//!   for [`idle`] (da-039jx). A long apply is chunked, and between chunks
//!   the side applying sends a [`BUSY`] frame, which a reader skips, and
//!   natively beside one that runs long too (da_dwsymwem): a
//!   first sync of 32k ops takes minutes and is not a dead peer. A store
//!   whose apply runs elsewhere ([`Store::yields`], a browser's CLI) is sent
//!   BUSYs while it runs too, and its chunks grow (da-89ujs): each is a
//!   process that commits, and a commit rewrites every index page the chunk
//!   touched, however few ops it held. They double while each lands
//!   within [`LANDS`], or twice the ops cost little more (da_1s22oxyu), so
//!   a page open a few seconds keeps what it applied,
//!   and such a copy asks for small rounds at first, which double while
//!   each lands within four (an [`Ask`]'s `round`, da-vvwzl): a round
//!   arrives whole before it applies.
//! - **Superseded.** Each side names its process in its handshake
//!   ([`boot`]). A dial from a peer's process other than the one a session
//!   this copy holds with it ran in, a page since reloaded, closes that
//!   session and waits it out before it goes on (da-vvwzl): a reopen
//!   supersedes its own stale session, and never runs beside it. So is the side verifying, whose hash
//!   of a big history takes minutes (da-0mwws), and the side signing the
//!   baselines a bulk import left, in chunks sized as an apply's, before a
//!   round's ops to a peer whose handshake says it `waits` (da-f7mmn).
//! - **One applies.** Every session of a copy runs on one thread, so a chunk
//!   that does not yield is sized by the clock and the apply yields between
//!   chunks; and one session applies at a time ([`Store::apply_gate`]),
//!   which a copy holding it answers a new one with: [`Why::Busy`], no
//!   failure on either side (da-h31wt).
//! - **Versions.** Two copies one version apart is the ordinary case:
//!   datum.day deploys on its schedule, a person's CLI updates on theirs. So
//!   a change to a frame is additive (da-2bnr6): a new field is optional and
//!   defaulted, a reader takes the old shape and the new (no
//!   `deny_unknown_fields`), and a new message or variant goes only to a copy
//!   that said it reads it, as `typed` and `proves` say. A change that can't
//!   be both bumps the ALPN, and two copies that speak different ones are
//!   told so in words, [`Failure::Protocol`]. A change to what the ops
//!   carry raises the sync floor instead: no entry op crosses it either way,
//!   and the copy below is told to update, in words that say no data is at
//!   risk (da-ryhmi, da-95avu). Two copies that say they `crosses` swap the
//!   chain's records alone across it ([`members`], da-52vdj), so a join
//!   joins; with one before that, a dialer is refused as [`Why::Upgrade`],
//!   and an acceptor, welcoming into a sync, is sent nothing and closed.
//!   A chain record's shape crosses a floor, so a change to it stays
//!   additive, as a frame's does. `tests/frames.json` holds one
//!   frame of each kind as the previous version wrote it: this version must
//!   read each, and write back every field it carried, or the test fails
//!   until the ALPN is bumped on purpose. A kind or a field this version
//!   writes and the file lacks fails as well (da-igio7), so the file holds
//!   all the deployed version writes and a field is kept from its first
//!   release. `DATUM_SYNC_RECORD_FRAMES=1 cargo test -p datum-sync-wire
//!   frames` records them again — with a bump, or for a new kind or field,
//!   when the file's diff only adds. The op lines a
//!   round carries and the rows [`Store::held`] returns are datum-core's,
//!   opaque here.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::future::Future;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use anyhow::{anyhow, bail, ensure, Context, Result};
use data_encoding::BASE32_NOPAD;
use futures_util::future::{select, Either};
use iroh::address_lookup::{
    AddressLookup, AddressLookupBuilder, AddressLookupBuilderError, Error as LookupError, Item,
    PkarrPublisher, PkarrResolver,
};
use iroh::endpoint::{
    presets, Connection, ConnectionError, Incoming, ReadError, ReadExactError, RecvStream,
    SendStream, TransportErrorCode, VarInt, WriteError,
};
pub use iroh::{Endpoint, EndpointAddr};
use iroh::{EndpointId, RelayMode, RelayUrl, SecretKey, TransportAddr, Watcher};
use n0_future::boxed::BoxStream;
use n0_future::time::{sleep, timeout, Instant};
use n0_future::StreamExt as _;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub mod split;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub mod web;

use split::{Next, Part, Split};

pub const ALPN: &[u8] = b"datum/sync/2";
/// `datum sync diff`: what two copies hold differently, read-only.
const DIFF: &[u8] = b"datum/sync-diff/1";
const MAX_FRAME: usize = 64 << 20;
const MAX_HELLO: usize = 64 << 10;
/// A frame from a dialer this copy has not admitted: its hello, and the
/// chain's records it proves itself a member by. Every other records frame,
/// from an admitted peer or one this copy dialed, is read to [`MAX_FRAME`]:
/// the records grow with each session of an agent, its claim, about 680 of
/// them filling a mebibyte (da_spjeo5t4, da_9p5pq5yl).
const MAX_RECORDS: usize = 1 << 20;
/// A session in which both sides keep writing still ends: after this many
/// rounds that were not full.
const MAX_ROUNDS: usize = 16;
/// Before its hash, from a copy whose state moved after the last round: a
/// write or another session's apply landed under the verify, so the hash is
/// not of the vector the peer judges it by (da-o2arv). A copy before it reads
/// a hash that differs, a MISMATCH, as it always did.
const MOVED: &str = "moved ";

/// The most ops a round sends (da-ymgiv): what a session cut short loses,
/// and what each side holds of it at once. A full round has more behind it,
/// and the session goes on while rounds are full, however many.
const ROUND: usize = 8192;

/// [`ROUND`], or `DATUM_SYNC_TEST_ROUND` (the tests).
fn round() -> usize {
    env("DATUM_SYNC_TEST_ROUND")
        .filter(|&n| n > 0)
        .unwrap_or(ROUND)
}

/// Whether this copy reads and sends an [`Ask`] (da-x5k3x):
/// `DATUM_SYNC_TEST_ASKS=0` plays a copy before it, which does neither.
fn asks() -> bool {
    env::<u8>("DATUM_SYNC_TEST_ASKS") != Some(0)
}

/// Ops per apply — the first, where a store [`yields`](Store::yields).
const CHUNK: usize = 64;
/// The first round a copy asks for: what arrives before its first apply, so
/// in seconds on a phone, and a slow peer's share of a split catch-up. Each
/// next round is sized by the clock, up to a [`ROUND`] (da-vvwzl, da_vyivb6v4).
const FIRST_ROUND: usize = 4 * CHUNK;
/// How long a chunk that yields may take and still double: a page open a
/// few seconds keeps what it applied (da-vvwzl). A round may take four.
/// A person's seconds, not the idle limit's, which a test shortens.
const LANDS: Duration = Duration::from_secs(2);
/// Ops in a session's first apply where the store does not yield: that
/// chunk holds every session's thread before anything has timed one, so it
/// is small, and [`pace`] sizes the rest (da-10nno).
const FIRST: usize = 8;
/// The most ops a doubling chunk grows to: one CLI process applying 8,192
/// ops peaked at 108 MiB, and a command typed meanwhile waits for it.
const MAX_CHUNK: usize = 8192;
/// The most addresses a handshake passes on: it is one [`MAX_HELLO`] frame.
const MAX_KNOWN: usize = 64;
/// datum-core's `peers::COPY`, which this crate cannot see.
const COPY: &str =
    "this peer is a copy of this database (same endpoint key); run `datum sync chain rekey` on one of them";

pub type Vector = BTreeMap<String, i64>;
/// Per endpoint, runs of seqs `[from, to]`.
pub type Runs = BTreeMap<String, Vec<[i64; 2]>>;

/// A round's request to a peer that [`asks`](Hello::asks): the vector, and
/// beside it the seqs this copy holds only provisionally, whose signed ops
/// the peer sends whatever the vector says (da-x5k3x). To any other peer
/// the vector goes alone.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ask {
    pub vector: Vector,
    #[serde(default)]
    pub provisional: Runs,
    /// The most ops the asking copy takes this round, where both say they
    /// [`sizes`](Hello::sizes); none, a [`ROUND`] (da-vvwzl).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub round: usize,
    /// The chunk it takes in place of the ops past `vector`, another peer
    /// bringing the rest, where both say they [`splits`](Hello::splits).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Part>,
}

/// A [`Part`] past every op: a session that waits on another's asks for
/// nothing, and is not over. `u32`: a page's `usize`.
const NOTHING: usize = u32::MAX as usize;

fn is_zero(n: &usize) -> bool {
    *n == 0
}
/// Per hid, the hash of the entry's row.
pub type Digest = BTreeMap<String, String>;

/// What applying a chunk of ops did.
pub struct Applied {
    pub applied: usize,
    /// Ops sent that this copy held already, applied or waiting: what was
    /// not, applied or kept to apply once what it waits on comes, was new to
    /// it, which the session's end reads (da-vvwzl).
    pub already_had: usize,
    pub conflicts: usize,
    /// Ops refused, each named with the reason.
    pub refused: Vec<String>,
    /// Ops this copy holds waiting for an op before them, after this chunk,
    /// and what the first waits for.
    pub held: usize,
    pub held_why: Option<String>,
}

/// Where a copy's ops live, and its local record of peers and sessions.
/// Not `Send`: a session runs on one thread, the browser's or the native
/// runtime's `block_on`.
#[allow(async_fn_in_trait)]
pub trait Store {
    /// How this copy names itself to a peer.
    fn label(&self) -> String;
    /// The sync chain this copy is in, and its unrevoked members; none
    /// when it is in no chain.
    async fn chain(&self) -> Result<Option<(String, usize)>>;
    /// Leave this copy's chain to join another, keeping its key, or with
    /// `dry_run` only say why it may not: only a copy holding nothing but
    /// its own data may (da-h7pnc).
    async fn leave(&self, dry_run: bool) -> Result<()>;
    async fn vector(&self) -> Result<Vector>;
    /// A round's request: the vector, and the seqs held only provisionally.
    async fn ask(&self) -> Result<Ask>;
    /// Every op `since` lacks, as JSON lines — for `peer`, whose filter, if
    /// it is a filtered reader, the lines pass (da-u81u1) — and every
    /// signed op at a seq in `asked`, which it holds only provisionally.
    /// At most `limit` of them, the lowest by HLC (da-ymgiv), a round that
    /// applies whole: each op's deps sort before it. The `skip` lowest stay
    /// out: another peer brings them (da_vyivb6v4).
    async fn ops_since(
        &self,
        peer: &str,
        since: &Vector,
        asked: &Runs,
        skip: usize,
        limit: usize,
    ) -> Result<Vec<String>>;
    /// Sign at most `n` of the entries no op covers as this copy's
    /// baselines, and say how many (da-f7mmn). One that signs none here
    /// leaves them to [`ops_since`](Store::ops_since), all at once.
    async fn sign(&self, _since: &Vector, _n: usize) -> Result<usize> {
        Ok(0)
    }
    async fn apply(&self, ops: &[String]) -> Result<Applied>;
    /// Whether [`apply`](Store::apply) awaits work done off this thread,
    /// so that a session can send meanwhile: a browser's CLI process.
    fn yields(&self) -> bool {
        false
    }
    /// Run `work`, which holds this thread, with `beat` on another until it
    /// returns ([`held`], da_dwsymwem). A store that never holds its thread
    /// for long runs it alone.
    #[cfg(not(target_family = "wasm"))]
    fn beside<T>(&self, _beat: impl Future<Output = ()> + Send, work: impl FnOnce() -> T) -> T {
        work()
    }
    /// `done` of a session's `of` received ops are applied.
    fn progress(&self, _done: usize, _of: usize) {}
    /// The peer filled the round received: the session has more rounds,
    /// though its vector, swapped before an import's baselines are signed,
    /// may not say how many ops (da-y8yde).
    fn more(&self) {}
    /// Whether a session holds this copy's [`apply_gate`](Store::apply_gate),
    /// in this process or another: a session begun meanwhile is refused as
    /// [`Why::Busy`], and would only bring the same ops again (da-h31wt).
    fn applying(&self) -> bool {
        false
    }
    /// Why a session begun while this copy is [`applying`](Store::applying)
    /// is refused, in words the dialer prints after `refused:`.
    fn busy_why(&self) -> &'static str {
        BUSY_WHY
    }
    /// Whether `e`, which ended a session past its handshake, is a write
    /// holding this copy's file. The session gives way to it as a handshake
    /// does: the peer is told it was busy, and neither side records a
    /// failure (da-2l0ha).
    fn gives_way(&self, _e: &anyhow::Error) -> bool {
        false
    }
    /// Whether a dial no person waits on ([`Asked`]) is refused as busy before
    /// it connects: while this copy is [`applying`](Store::applying), unless
    /// its dials wait a turn of their own first.
    fn dial_busy(&self) -> bool {
        self.applying()
    }
    /// Wait until no other session applies into this copy, and hold it
    /// until what this returns drops: one applies at a time, and its writes
    /// wait out no other's.
    fn apply_gate(&self) -> impl Future<Output = Result<impl Sized>> {
        async { Ok(()) }
    }
    /// Round `n` of a session sends ops, `left` of them from here in all:
    /// exact in a round short of [`ROUND`], the last, and in a full one as
    /// many as this copy's vector holds past the peer's (da-ija0z).
    fn round(&self, _n: usize, _left: usize) {}
    /// Round `n` reads what it sends, `signed` of an import's baselines
    /// signed so far: the slow part of a first round (da-la01w).
    fn preparing(&self, _n: usize, _signed: usize) {}
    /// `done` of the `of` ops a round sends are on the wire.
    fn sent(&self, _done: usize, _of: usize) {}
    /// `n` of the ops a round receives have come.
    fn got(&self, _n: usize) {}
    /// A session served to `peer` begins (`on`), or ends: a copy serving
    /// one need not dial it as well (da-ymgiv).
    fn serving(&self, _peer: &str, _on: bool) {}
    /// Whether a session served to `peer` is open now.
    fn serves(&self, _peer: &str) -> bool {
        false
    }
    /// A session this copy dialed to `peer` passed its handshake (`on`), or
    /// ended: a dial from the peer meanwhile is refused as busy (da-mghh3).
    fn carrying(&self, _peer: &str, _on: bool) {}
    /// Whether a session this copy dialed to `peer` is past its handshake.
    fn carries(&self, _peer: &str) -> bool {
        false
    }
    /// A session this copy dials reached its peer, over `conn`, a new
    /// connection or one `kept`: datum.day closes a new one as busy when a
    /// session served first takes its turn (da-gvia0), never a kept one,
    /// which may carry that session. Until then its dial gives way to the
    /// peer's crossing it (da-jr2gp).
    fn reached(&self, _conn: &Connection, _kept: bool) {}
    /// A redeem's dial to `addr` failed with `e`: `label` is the inviter's,
    /// where it is the one dialed (da_darmwrph).
    fn tried(&self, _addr: &EndpointAddr, _label: Option<&str>, _e: &anyhow::Error) {}
    /// The session's ops are all applied, and its verify begins.
    fn verifying(&self) {}
    /// The state hash, over what a session with `peer` shares: summed, or
    /// ordered for a copy before da-9ln3s. One whose work is done off this
    /// thread lets the session send meanwhile.
    async fn verify(&self, peer: &str, sums: bool) -> Result<String>;
    /// That state hash, and each row's own by hid (da-n0ruf).
    async fn digest(&self, peer: &str) -> Result<(String, Digest)>;
    /// What this copy holds of each of `hids`, as it shares it with `peer`:
    /// its row and its ops.
    async fn held(&self, peer: &str, hids: &[String]) -> Result<Vec<serde_json::Value>>;
    /// `peer` introduced itself as `label` at `addr`: record it, and when
    /// it `dialed` this copy, admit it (as a peer, or by `invite`) or fail
    /// saying why not; a redeemer names its own `chain`, and how many
    /// entries it `holds`. When this copy dialed it, `invite` is the one
    /// it just redeemed there. Whether it is new to this copy comes back.
    /// Admitted, what it said it runs is recorded, and a copy behind it
    /// warns to upgrade — and syncs on (da-3zqyv). A dialer this copy's
    /// chain does not hold fails as [`Why::NotMember`]; asked again with
    /// its `records`, it is admitted if they make it a member (da-2u95o).
    #[allow(clippy::too_many_arguments)]
    async fn handshake(
        &self,
        peer: &str,
        label: &str,
        addr: &EndpointAddr,
        invite: Option<&str>,
        chain: Option<&str>,
        holds: u64,
        version: &Version,
        records: Option<&[String]>,
        dialed: bool,
    ) -> Result<bool>;
    /// This copy's chain records, as op lines: what it shows a member that
    /// has not heard it joined (da-2u95o), and what crosses a floor
    /// ([`members`]). Those waiting on an entry op this copy lacks too.
    async fn records(&self) -> Result<Vec<String>>;
    /// Hold the chain's records a peer across a sync floor sent, each until
    /// the ops before it arrive (da-52vdj): any line that is no record is
    /// refused, so no entry op crosses.
    async fn hold(&self, records: &[String]) -> Result<()>;
    /// How many entries this copy holds, as `datum sync holds` counts them
    /// (life data: no spec, layout or alias): a reader invite refuses a
    /// redeemer holding any, which a reader's fold would hide (da-tti3w).
    async fn holds(&self) -> Result<u64>;
    /// `met`: the members' addresses `peer` passed on, to keep for each
    /// member this copy has not itself seen (da-fly3f), and their words of
    /// when each reached the chain, to keep the newest of. `offline`: the
    /// session failed before it reached `peer` (da-ueb4p).
    async fn record_session(
        &self,
        peer: &str,
        vector: Option<&Vector>,
        verify: Option<bool>,
        error: Option<&anyhow::Error>,
        offline: bool,
        met: (&[EndpointAddr], &[String]),
    ) -> Result<()>;
    /// Where this copy last saw the members of its chain, to pass on, and
    /// when each reached it: this copy's own signed word that it does now
    /// and the newest it holds of each other member (da_hovcm9gb).
    async fn known(&self) -> Result<(Vec<EndpointAddr>, Vec<String>)>;
    /// The order to carry to `peer` that it delete its copy (da-n0uj1.6),
    /// as this copy's chain records, if it carries one.
    async fn wipe_order(&self, _peer: &str) -> Result<Option<Vec<String>>> {
        Ok(None)
    }
    /// Carry out an order `peer` brought, if `records` hold one this copy's
    /// own chain takes, and say what it did; none when they hold none.
    async fn wipe(&self, _peer: &str, _records: &[String]) -> Result<Option<String>> {
        Ok(None)
    }
    /// Whether `peer` is a live member of this copy's chain.
    async fn admitted(&self, _peer: &str) -> Result<bool> {
        Ok(false)
    }
    /// `peer` said it carried out the order this copy brought it.
    async fn wiped(&self, _peer: &str) -> Result<()> {
        Ok(())
    }
    /// What this copy runs, said in its handshake (da-3zqyv).
    fn version(&self) -> Version;
    /// Mark this copy's pending join, the invite [`redeem`] presents, given
    /// way on once a member was reached, which may have admitted it: kept on
    /// the join, so a restart before the next attempt keeps it (da-6ziyj).
    async fn mark_gave_way(&self) -> Result<()>;
    /// Whether the pending join is so marked.
    async fn marked_gave_way(&self) -> Result<bool>;
}

fn short(id: &str) -> &str {
    &id[..id.len().min(10)]
}

fn env<T: std::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok()?.parse().ok()
}

/// [`idle`]'s seconds where there is no environment to name them: datum.day's
/// tests, through `web::Node::bind` (da-eqjri). 0 is unset. One for the
/// process, as the environment is: every node a page binds is the page's,
/// and so its test's.
static IDLE_S: AtomicU64 = AtomicU64::new(0);

/// How long a session may go with no frame moving either way
/// (`DATUM_SYNC_TIMEOUT_S` or [`IDLE_S`], for the tests).
fn idle() -> Duration {
    idle_of(IDLE_S.load(Relaxed))
}

fn idle_of(set: u64) -> Duration {
    let set = Some(set).filter(|&s| s > 0);
    Duration::from_secs(set.or_else(|| env("DATUM_SYNC_TIMEOUT_S")).unwrap_or(60))
}

/// How long a dial with no person waiting ([`Asked`]) may take to reach a
/// member: `DATUM_SYNC_DIAL_TIMEOUT_S`, else [`idle`]. Its own, so a test can give up on an offline member fast
/// and still give its live sessions [`idle`]'s whole limit (da-c6v27).
fn dial_limit() -> Duration {
    dial_limit_of(env("DATUM_SYNC_DIAL_TIMEOUT_S"))
}

fn dial_limit_of(set: Option<u64>) -> Duration {
    set.filter(|&s| s > 0)
        .map_or_else(idle, Duration::from_secs)
}

/// How long a dial may take with a person waiting on it (da-75rbi). A live
/// dial measured 0.2 s from the relay's address, and at worst 3.5 s of a dozen
/// over a link of 500 ms RTT and 10% loss, 2.1 s at 1 s RTT and 20%. [`idle`]
/// or `DATUM_SYNC_DIAL_TIMEOUT_S` may say otherwise.
const ASKED: Duration = Duration::from_secs(5);

fn asked_limit_of(set: Option<u64>) -> Duration {
    set.filter(|&s| s > 0)
        .map_or_else(|| ASKED.min(idle()), Duration::from_secs)
}

/// A dial with a person waiting on it, `datum sync`'s: reaching the member
/// takes [`ASKED`] from here in all, and a session once connected keeps
/// [`idle`]'s whole limit.
pub struct Asked {
    limit: Duration,
    at: Instant,
}

impl Asked {
    /// Started now.
    pub fn now() -> Self {
        Asked {
            limit: asked_limit_of(env("DATUM_SYNC_DIAL_TIMEOUT_S")),
            at: Instant::now(),
        }
    }

    fn left(&self) -> Duration {
        self.limit.saturating_sub(self.at.elapsed())
    }
}

async fn within<T>(f: impl Future<Output = Result<T>>) -> Result<T> {
    within_of(idle(), f).await
}

async fn within_of<T>(limit: Duration, f: impl Future<Output = Result<T>>) -> Result<T> {
    timeout(limit, f).await.map_err(|_| {
        let why = format!("timed out: nothing moved for {:.0}s", limit.as_secs_f32());
        Failed(Failure::TimedOut, why)
    })?
}

// ─── Wire ───────────────────────────────────────────────────────────────────

/// Where datum.day redeems a ticket (da-l9kdr): the ticket rides in the
/// fragment, which a browser never sends to a server.
pub const JOIN: &str = "https://datum.day/sync/join#";

/// A one-time invite: where to dial — the inviter first, then the peers it
/// knows, any of which can admit the redeemer in a chain — and the secret.
#[derive(Serialize, Deserialize)]
pub struct Ticket {
    pub addrs: Vec<EndpointAddr>,
    pub secret: String,
    #[serde(flatten)]
    pub about: About,
}

/// What a ticket says of itself, for a redeemer to ask before it joins
/// (da-l9kdr): the inviting copy, its chain, and when the invite expires
/// (unix seconds); its database's name, and whom the invite admits, `member`
/// or `reader`, with a filtered reader's fields (da-wm9wb). A ticket made
/// before any of these were carried has none.
#[derive(Serialize, Deserialize, Default)]
pub struct About {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub db: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<String>>,
    /// An agent's code (da-bdyor): the label its copies join as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// An agent's code (da_jevdt48z): what its copies are sent, a sync
    /// filter's JSON, `{}` for everything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reads: Option<serde_json::Value>,
    /// An agent's code (docs/sync-vault.md §4.3 step 2): its own grant to the
    /// chain's vault, as `sync vault keep` takes one, in the clear, since the
    /// code already holds the agent's device key. Never in a join link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault: Option<serde_json::Value>,
}

/// A pasted code or link with every whitespace character taken out
/// (da-uss21): none of base32, a link or `datum-agent:` holds one, so a space
/// or a line break is a chat's or a form's wrap, never content.
pub fn unwrapped(s: &str) -> String {
    s.split_whitespace().collect()
}

/// The machine's time since the epoch, in a browser too: `None` for a clock
/// before it. The one sanctioned read here, since `datum_parse`'s
/// `system_timestamp` has no clock on wasm32-unknown-unknown (chrono's `wasmbind`
/// is off), where n0_future's reads the browser's.
#[allow(clippy::disallowed_methods)]
fn since_epoch() -> Option<Duration> {
    use n0_future::time::SystemTime;
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()
}

/// Seconds since the epoch, in a browser too.
pub fn unix_now() -> u64 {
    since_epoch().map_or(0, |d| d.as_secs())
}

impl Ticket {
    pub fn encode(&self) -> Result<String> {
        Ok(BASE32_NOPAD.encode(&serde_json::to_vec(self)?))
    }

    /// The join link a browser opens, and `join` takes as well.
    pub fn link(&self) -> Result<String> {
        Ok(format!("{JOIN}{}", self.encode()?))
    }

    /// A ticket, or a join link holding one (whatever precedes its `#`).
    pub fn decode(s: &str) -> Result<Self> {
        let s = unwrapped(s);
        let s = s.rsplit('#').next().unwrap_or(&s);
        let bytes = BASE32_NOPAD
            .decode(s.to_uppercase().as_bytes())
            .context("not a datum sync ticket")?;
        serde_json::from_slice(&bytes).context("not a datum sync ticket")
    }
}

/// What a copy runs (da-3zqyv): its datum build and its schema version.
/// Both are missing from a copy before it, and read as `""` and 0.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Version {
    #[serde(default)]
    pub datum: String,
    #[serde(default)]
    pub schema: u32,
    /// The lowest schema this copy syncs with (da-ryhmi): the highest a
    /// migration it ran declared. A copy before it says none, and reads no
    /// [`Why::Upgrade`].
    #[serde(default)]
    pub floor: Option<u32>,
}

/// Said of every floor's refusal: nothing moved, and nothing will until both
/// are updated (da-95avu). A refusal from a copy before this has no such
/// sentence, so a refused dialer adds it to their words ([`refused`]).
const NO_RISK: &str = "Nothing was sent or written, and no data is at risk.";

/// Why `mine`, this copy's, and `theirs` can't sync (da-ryhmi): one runs a
/// schema below the other's floor. The words this copy says, then those for
/// the other: each names the other copy, and the one below is told to
/// update, with the datum the other runs where it says (da-esct2).
fn below_floor(mine: (&Version, &str), theirs: (&Version, &str)) -> Option<(String, String)> {
    let upgrade = |(v, with): (&Version, &str), needs: u32, runs: u32| {
        let datum = v.datum.split_whitespace().next();
        let datum = datum.map_or(String::new(), |d| format!(" ({with} runs datum {d})"));
        format!("update datum to sync with {with}: it needs schema {needs}, this copy runs {runs}{datum}. {NO_RISK}")
    };
    let behind = |who: &str, runs: u32, needs: u32| {
        format!("{who} runs schema {runs}, below this copy's sync floor {needs}: it must update datum to sync. {NO_RISK}")
    };
    let floor = |v: &Version| v.floor.unwrap_or(0);
    let ((m, me), (t, them)) = (mine, theirs);
    if floor(t) > m.schema {
        return Some((
            upgrade(theirs, floor(t), m.schema),
            behind(me, m.schema, floor(t)),
        ));
    }
    (floor(m) > t.schema).then(|| {
        (
            behind(them, t.schema, floor(m)),
            upgrade(mine, floor(m), t.schema),
        )
    })
}

/// Said in place of [`NO_RISK`] of a session across a floor that moved the
/// chain's records alone ([`members`]). The vault says it too, byte for
/// byte (datum-sync's `vault::bundle::CROSSED`): change both.
const CROSSED: &str =
    "Only the chain's membership crossed: no entry was sent or written, and no data is at risk.";

/// A floor's words, said of a session that crossed it.
fn crossed(why: &str) -> String {
    let why = why.strip_suffix(NO_RISK).unwrap_or(why).trim_end();
    format!("{why} {CROSSED}")
}

#[derive(Serialize, Deserialize)]
struct Hello {
    label: String,
    addr: EndpointAddr,
    invite: Option<String>,
    /// A redeemer's own chain, empty for none (da-mepav).
    chain: Option<String>,
    /// A redeemer's entries, as `datum sync holds` counts them (da-tti3w).
    #[serde(default)]
    holds: u64,
    /// The dialer answers a [`Reply::Prove`], and reads [`Why::NotMember`];
    /// a copy before da-2u95o does neither.
    #[serde(default)]
    proves: bool,
    /// The dialer reads a [`Reply::Refusal`]; one that does not say so, a
    /// copy before da-b6xh6, is refused the old way.
    #[serde(default)]
    typed: bool,
    /// The dialer reads [`Why::Busy`]; a copy before da-h31wt does not.
    #[serde(default)]
    busy: bool,
    /// Where the dialer last saw the chain's members (da-fly3f); a redeemer,
    /// not yet one of them, says none.
    #[serde(default)]
    known: Vec<EndpointAddr>,
    /// When the dialer and the members it holds a word of last reached the
    /// chain, each word signed by its member (da_hovcm9gb).
    #[serde(default)]
    presence: Vec<String>,
    /// The most ops a round of the dialer's carries ([`ROUND`]); a copy
    /// before da-ymgiv says none, and ends after [`MAX_ROUNDS`] rounds.
    #[serde(default)]
    round: usize,
    /// The dialer skips a [`BUSY`] ahead of a round's ops, which a copy
    /// signing baselines sends (da-f7mmn); a copy before it does not.
    #[serde(default)]
    waits: bool,
    /// The dialer reads an [`END`] for a round's vector (da-3l8ay); a copy
    /// before it does not, and is never sent one.
    #[serde(default)]
    ends: bool,
    /// The dialer verifies by the summed state hash (da-9ln3s); with a copy
    /// before it, both send the ordered one. The sum binds copies that are
    /// not adversaries, not chosen rows: nothing outside the chain attests
    /// to it (datum-core's `Db::sync_state_hash`).
    #[serde(default)]
    sums: bool,
    /// The dialer reads a round's request as an [`Ask`], and sends one to
    /// an acceptor that says so too (da-x5k3x); a copy before it sends and
    /// reads the vector alone, and is sent by vector, as before.
    #[serde(default)]
    asks: bool,
    /// The dialer keeps the connection open once the session ends, for the
    /// next either side runs on it (da-3jcth); a copy before it closes it.
    #[serde(default)]
    keeps: bool,
    /// The dialer reads a [`Reply::Wipe`] and answers it (da-n0uj1.6).
    #[serde(default)]
    obeys: bool,
    /// An order that the acceptor delete its copy: the dialer's chain
    /// records, which hold it. A copy before it ignores them.
    #[serde(default)]
    wipe: Vec<String>,
    /// The dialer takes a session across a sync floor that moves the chain's
    /// records alone ([`members`], da-52vdj); a copy before it is refused.
    #[serde(default)]
    crosses: bool,
    /// The dialer's process ([`boot`]): a dial from another than the one a
    /// session this copy holds with it ran in supersedes that session
    /// (da-vvwzl). A copy before it says none, and supersedes nothing.
    #[serde(default)]
    boot: String,
    /// The dialer sends at most an [`Ask`]'s `round` of ops a round, and
    /// asks for one (da-vvwzl); a copy before it sends a [`ROUND`].
    #[serde(default)]
    sizes: bool,
    /// A redeemer reads the chain's records before the first round
    /// ([`lead`], da_baqj2fba); a copy before it is sent none.
    #[serde(default)]
    leads: bool,
    /// The dialer reads an [`Ask`]'s [`Part`], and a [`BUSY`] ahead of the
    /// reply: a page in several sessions runs one process at a time
    /// (da_vyivb6v4). A copy before it reads neither, and is sent neither.
    #[serde(default)]
    splits: bool,
    #[serde(flatten)]
    version: Version,
}

#[derive(Serialize, Deserialize)]
enum Reply {
    Welcome {
        label: String,
        addr: EndpointAddr,
        /// Where the acceptor last saw the chain's members (da-fly3f).
        #[serde(default)]
        known: Vec<EndpointAddr>,
        /// As [`Hello`]'s.
        #[serde(default)]
        presence: Vec<String>,
        /// As [`Hello`]'s.
        #[serde(default)]
        round: usize,
        /// As [`Hello`]'s.
        #[serde(default)]
        waits: bool,
        /// As [`Hello`]'s.
        #[serde(default)]
        ends: bool,
        /// As [`Hello`]'s.
        #[serde(default)]
        sums: bool,
        /// As [`Hello`]'s.
        #[serde(default)]
        asks: bool,
        /// As [`Hello`]'s.
        #[serde(default)]
        keeps: bool,
        /// As [`Hello`]'s.
        #[serde(default)]
        crosses: bool,
        /// As [`Hello`]'s.
        #[serde(default)]
        boot: String,
        /// As [`Hello`]'s.
        #[serde(default)]
        sizes: bool,
        /// As [`Hello`]'s.
        #[serde(default)]
        leads: bool,
        /// As [`Hello`]'s.
        #[serde(default)]
        splits: bool,
        #[serde(flatten)]
        version: Version,
    },
    /// A refusal's words alone: to and from a copy before da-b6xh6.
    Refused(String),
    Refusal {
        why: String,
        kind: Why,
    },
    /// The acceptor has not heard of the dialer: the dialer sends its
    /// chain's records, a frame holding a list of op lines, and reads the
    /// reply to them (da-2u95o).
    Prove,
    /// The dialer is no member: the chain ordered it to delete its copy, and
    /// these are the acceptor's chain records, which hold the order. The
    /// dialer answers whether it did, a frame holding `true` or `false`.
    /// Only to a dialer that `obeys` (da-n0uj1.6).
    Wipe(Vec<String>),
}

impl Reply {
    /// Refuse the dialer of `hello` with `kind` and `why`, in the form it
    /// reads: a copy before da-2u95o knows no [`Why::NotMember`].
    fn refusal(hello: &Hello, kind: Why, why: String) -> Self {
        match (hello.typed, kind) {
            (false, _) => Reply::Refused(why),
            (true, Why::NotMember) if !hello.proves => Reply::Refusal {
                why,
                kind: Why::Other,
            },
            (true, Why::Busy) if !hello.busy => Reply::Refusal {
                why,
                kind: Why::Other,
            },
            (true, Why::Upgrade) if hello.version.floor.is_none() => Reply::Refusal {
                why,
                kind: Why::Other,
            },
            (true, kind) => Reply::Refusal { why, kind },
        }
    }
}

/// A refusal's [`Failed`]. An older acceptor's has words alone; the one
/// kind a redeemer routes on, try the next address, is read from them as it
/// was before da-b6xh6, and any other is [`Why::Other`]. The words are
/// datum-core's `UNKNOWN_INVITE` as such a copy sends them: a suffix, since
/// an older datum.day sends «Error: unknown invite» (da-16d3s).
fn refused(why: String, kind: Option<Why>) -> anyhow::Error {
    let kind = kind.unwrap_or(match why.ends_with("unknown invite") {
        true => Why::UnknownInvite,
        false => Why::Other,
    });
    // Its words say what to do, naming the copy that refused.
    let why = match kind {
        Why::Upgrade if why.ends_with(NO_RISK) => why,
        Why::Upgrade => format!("{why}. {NO_RISK}"),
        _ => format!("refused: {why}"),
    };
    Failed(Failure::Refused(kind), why).into()
}

/// Sent between the chunks of a long apply; progress, and otherwise ignored.
/// No JSON frame and no op line is a NUL byte, and it is not the empty frame.
const BUSY: &[u8] = &[0];
/// Sent for a round's vector by a copy that applied a full round it mostly
/// held already: two members sending one copy a catch-up at once read its
/// vector before either applied, and send it the same ops, round after round.
/// The session ends there, and the other carries the catch-up (da-3l8ay).
/// No vector is it.
const END: &[u8] = b"end";

async fn put(s: &mut SendStream, b: &[u8]) -> Result<()> {
    within(async {
        s.write_all(&(b.len() as u32).to_be_bytes()).await?;
        s.write_all(b).await?;
        Ok(())
    })
    .await
}

async fn get(r: &mut RecvStream, max: usize) -> Result<Vec<u8>> {
    within(async {
        let mut n = [0u8; 4];
        r.read_exact(&mut n).await?;
        let n = u32::from_be_bytes(n) as usize;
        ensure!(n <= max, "frame of {n} bytes is over the limit");
        let mut b = vec![0u8; n];
        r.read_exact(&mut b).await?;
        Ok(b)
    })
    .await
}

async fn put_json(s: &mut SendStream, v: &impl Serialize) -> Result<()> {
    put(s, &serde_json::to_vec(v)?).await
}

/// The next frame that is not a [`BUSY`].
async fn get_json<T: DeserializeOwned>(r: &mut RecvStream, max: usize) -> Result<T> {
    loop {
        let f = get(r, max).await?;
        if f != BUSY {
            return Ok(serde_json::from_slice(&f)?);
        }
    }
}

// ─── The session ────────────────────────────────────────────────────────────

/// One sync with one peer.
#[derive(Debug, Serialize)]
pub struct Report {
    pub label: String,
    pub id: String,
    /// The peer was added by this session.
    pub added: bool,
    /// The session redeemed an invite.
    pub redeemed: bool,
    pub sent: usize,
    /// Of `sent`, the fields' specs and the chain's own records, which a
    /// person who logged one entry does not expect to count (da_0b5g04v9):
    /// what is left is entries' changes.
    pub sent_specs: usize,
    pub sent_records: usize,
    pub got: usize,
    pub conflicts: usize,
    /// Ops received that this copy refused, and the first one's why: on a
    /// page, where stderr reaches no one, the line is what says it
    /// (da_immyclv1).
    pub refused: usize,
    pub refused_why: Option<String>,
    /// Ops this copy holds waiting for an op before them, as its last apply
    /// left them, and what the first waits for: a round that keeps nothing
    /// is asked for again.
    pub held: usize,
    pub held_why: Option<String>,
    /// Whether the two state hashes agree. None when they differ and one
    /// copy is ahead of the other: no verdict (da-t3ey2).
    pub verified: Option<bool>,
    /// The verify in words, as [`verdict`] says it.
    pub verify: String,
    /// It was no sync: this copy answered the peer's `sync diff`.
    pub diffed: bool,
    /// The peer's version vector, as it last sent it.
    pub vector: Vector,
    /// The members' addresses the peer passed on.
    #[serde(skip)]
    met: Vec<EndpointAddr>,
    /// The words of when members reached the chain the peer passed on.
    #[serde(skip)]
    presence: Vec<String>,
    /// The most ops a round of the peer's carries, as its handshake said.
    #[serde(skip)]
    round: usize,
    /// The peer skips a BUSY ahead of a round's ops, as its handshake said.
    #[serde(skip)]
    waits: bool,
    /// The peer reads an [`END`], as its handshake said.
    #[serde(skip)]
    ends: bool,
    /// The peer verifies by the summed state hash, as its handshake said.
    #[serde(skip)]
    sums: bool,
    /// The peer reads and sends an [`Ask`], as both handshakes said.
    #[serde(skip)]
    asks: bool,
    /// The peer reads an [`Ask`]'s `round`, as both handshakes said.
    #[serde(skip)]
    sizes: bool,
    /// The peer reads an [`Ask`]'s [`Part`], as both handshakes said.
    #[serde(skip)]
    splits: bool,
    /// Ops received that this copy held already.
    #[serde(skip)]
    already_had: usize,
    /// The chain of one this copy left to redeem the invite, and the chain
    /// it joined (da-h7pnc).
    pub left: Option<(String, String)>,
    /// How the session reached the peer, as `datum sync -v` says it.
    #[serde(skip)]
    pub route: Option<String>,
    /// The round trip to the peer over that path, as the connection measured
    /// it: a page's sync log says it.
    pub rtt_ms: Option<u64>,
    /// It ran on a connection kept from an earlier session (da-3jcth).
    pub kept: bool,
    /// The two copies are on either side of a sync floor: the session moved
    /// the chain's records alone, and this says which must update
    /// (da-52vdj). No sync, and no verify.
    pub floor: Option<String>,
}

impl Report {
    fn new(label: String, id: String, added: bool, redeemed: bool, met: Vec<EndpointAddr>) -> Self {
        Report {
            label,
            id,
            added,
            redeemed,
            met,
            presence: Vec::new(),
            sent: 0,
            sent_specs: 0,
            sent_records: 0,
            got: 0,
            conflicts: 0,
            refused: 0,
            refused_why: None,
            held: 0,
            held_why: None,
            verified: None,
            verify: String::new(),
            diffed: false,
            vector: BTreeMap::new(),
            left: None,
            round: 0,
            route: None,
            rtt_ms: None,
            kept: false,
            waits: false,
            ends: false,
            sums: false,
            asks: false,
            sizes: false,
            splits: false,
            already_had: 0,
            floor: None,
        }
    }
}

impl std::fmt::Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.diffed {
            return write!(f, "{}: answered its sync diff", self.label);
        }
        // Its words name the other copy.
        if let Some(floor) = &self.floor {
            return f.write_str(floor);
        }
        write!(
            f,
            "{}: sent {}{}, got {}, conflicts {}, ",
            self.label,
            self.sent,
            of_them(self.sent, self.sent_specs, self.sent_records),
            self.got,
            self.conflicts,
        )?;
        if let Some(why) = &self.refused_why {
            write!(f, "refused {} (first: {why}), ", self.refused)?;
        }
        if let Some(why) = &self.held_why {
            write!(f, "{} waiting (first: {why}), ", self.held)?;
        }
        f.write_str(&self.verify)
    }
}

/// What a count is, where any of it is no entry's change: ` (1 entry, 1
/// spec, 2 chain records)`, naming every kind (da_bde7c0bb); entries alone,
/// nothing.
fn of_them(sent: usize, specs: usize, records: usize) -> String {
    if specs + records == 0 {
        return String::new();
    }
    let entries = sent.saturating_sub(specs + records);
    let said: Vec<String> = [
        (entries, "entry", "entries"),
        (specs, "spec", "specs"),
        (records, "chain record", "chain records"),
    ]
    .into_iter()
    .filter(|(n, ..)| *n > 0)
    .map(|(n, one, many)| format!("{n} {}", if n == 1 { one } else { many }))
    .collect();
    format!(" ({})", said.join(", "))
}

/// Whether an op line is a field's spec, and whether it is one of the
/// chain's records. A line that does not read is neither.
fn spec_and_record(op: &str) -> (bool, bool) {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Line {
        kind: String,
        slug: String,
    }
    let l: Line = serde_json::from_str(op).unwrap_or_default();
    (l.slug.starts_with("spec:"), l.kind == "chain")
}

/// A session that failed after the handshake, and what it had moved by then.
#[derive(Debug)]
pub struct Lost(pub Report, pub anyhow::Error);

impl std::fmt::Display for Lost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Lost(rep, e) = self;
        if rep.got + rep.sent > 0 {
            write!(f, "applied {} op(s) and sent {}, then: ", rep.got, rep.sent)?;
        }
        write!(f, "{e:#}")
    }
}

impl std::error::Error for Lost {}

/// Why a copy refuses a session, sent beside its words so a redeemer acts
/// on the kind, never on the text (da-b6xh6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    UnknownInvite,
    InviteUsed,
    InviteExpired,
    /// The refusing copy's sync is paused.
    Paused,
    /// The dialer is no member of the chain as the refusing copy holds it.
    NotMember,
    /// The refusing copy is applying another session's ops: try again
    /// later, which is no failure (da-h31wt).
    Busy,
    /// The refusing copy deleted itself, as the order the dialer carried
    /// said: only to a dialer that carried one (da-n0uj1.6).
    Wiped,
    /// One of the two copies runs a schema below the other's sync floor
    /// (da-ryhmi), and must update datum: the words say which.
    Upgrade,
    Other,
}

/// A [`Store`]'s refusal of a handshake: its [`Why`], and its words.
#[derive(Debug)]
pub struct Refusal(pub Why, pub String);

/// Why a dial failed, where its caller acts on it (da-b6xh6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The other copy refused it.
    Refused(Why),
    /// It reached no one.
    Unreachable,
    /// Nothing moved for [`idle`].
    TimedOut,
    /// It reached no one, and the ticket's invite had expired.
    Late,
    /// The other copy speaks another version of the protocol (da-2bnr6).
    Protocol,
}

/// A dial's [`Failure`], and its words.
#[derive(Debug)]
pub struct Failed(pub Failure, pub String);

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

impl std::error::Error for Refusal {}
impl std::error::Error for Failed {}

/// `e`'s [`Failure`], if it is a [`Failed`].
pub fn failure(e: &anyhow::Error) -> Option<Failure> {
    e.downcast_ref::<Failed>().map(|f| f.0)
}

/// A dial this copy closed for the peer's session with it (da-vj3ly).
fn closed_carried(label: &str) -> anyhow::Error {
    Failed(
        Failure::Refused(Why::Busy),
        format!("{label} {CARRIED_WHY}"),
    )
    .into()
}

/// Whether `e` is a dial given way to a session between the two copies
/// already: closed by this copy, or refused by the peer (da-mghh3). The
/// refusal says so only in its words: a [`Why`] of its own would be one a
/// copy a version back cannot read.
pub fn gave_way(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Failed>()
        .is_some_and(|f| f.0 == Failure::Refused(Why::Busy) && f.1.ends_with(CARRIED_WHY))
}

/// Whether `e` is a session this copy refused for applying another, telling
/// its dialer, in [`BUSY_WHY`], that this copy syncs again once done. Not a
/// dial closed as busy, which a session between the two copies carries.
pub fn refused_applying(e: &anyhow::Error) -> bool {
    failure(e) == Some(Failure::Refused(Why::Busy)) && e.root_cause().to_string() == BUSY_WHY
}

/// Await `work`, sending a [`BUSY`] every quarter of [`idle`] until it ends.
/// Only work that awaits something done off this thread lets one out.
async fn busy<T>(s: &mut SendStream, work: impl Future<Output = Result<T>>) -> Result<T> {
    // Test knob: the keepalives off (the mutation control).
    let keepalive = env::<u8>("DATUM_SYNC_TEST_KEEPALIVE") != Some(0);
    let mut work = pin!(work);
    loop {
        // A BUSY is sent outside the race: one dropped half-sent would cut
        // the stream's framing.
        match select(work.as_mut(), pin!(sleep(idle() / 4))).await {
            Either::Left((done, _)) => return done,
            Either::Right(_) if keepalive => put(s, BUSY).await?,
            Either::Right(_) => {}
        }
    }
}

/// [`busy`] for work that holds this thread, a native chunk: the [`BUSY`]s
/// go from another one ([`Store::beside`]). Sent only between chunks, they
/// stopped for as long as one took, and one fsync a loaded disk stalled past
/// [`idle`] lost the session (da_dwsymwem).
#[cfg(not(target_family = "wasm"))]
async fn held<T>(
    store: &impl Store,
    s: &mut SendStream,
    work: impl Future<Output = Result<T>>,
) -> Result<T> {
    let mut work = pin!(work);
    std::future::poll_fn(|cx| {
        let (done, ended) = tokio::sync::oneshot::channel::<()>();
        let mut sent = Ok(());
        let beat = async {
            let ended = async {
                let _ = ended.await;
                Ok(())
            };
            sent = busy(s, ended).await;
        };
        let polled = store.beside(beat, || {
            let _done = done;
            work.as_mut().poll(cx)
        });
        sent?;
        polled
    })
    .await
}

/// A page's store runs its work off this thread: nothing to send beside it.
#[cfg(target_family = "wasm")]
async fn held<T>(
    _: &impl Store,
    _: &mut SendStream,
    work: impl Future<Output = Result<T>>,
) -> Result<T> {
    work.await
}

/// Apply `ops` under the store's [`apply_gate`](Store::apply_gate), in
/// chunks, and between chunks send a [`BUSY`]: where the store
/// [`yields`](Store::yields) a [`CHUNK`] first, each run [`busy`], and then
/// twice the last while one lands within [`LANDS`] ([`grown`]), and
/// otherwise a [`FIRST`] and then as many as take [`idle`]`/16`, at most
/// twice the last ([`pace`]) — never over [`MAX_CHUNK`]. `size`
/// is the session's: a round goes on at the size the last ended at, where
/// each began at its first again, and a big catch-up paid a process a chunk
/// eight times a round (da-dwm2y). Its [`progress`](Store::progress) is the
/// copy's, over every session open: `split`'s.
async fn apply(
    store: &impl Store,
    s: &mut SendStream,
    ops: &[String],
    rep: &mut Report,
    (size, last): (&mut usize, &mut Option<Duration>),
    (split, by): (&Splitting, u64),
) -> Result<()> {
    if ops.is_empty() {
        return Ok(());
    }
    // Applying from the first chunk, which may be the whole round.
    let progress = |n| {
        let (done, of) = split.with(|s, _| {
            s.done += n;
            (s.done.min(s.of), s.of)
        });
        store.progress(done, of);
    };
    progress(0);
    // Test knob: the keepalives off (the mutation control).
    let keepalive = env::<u8>("DATUM_SYNC_TEST_KEEPALIVE") != Some(0);
    // The peer has read this round's last frame, and skips a BUSY: one as
    // the wait begins, which may follow another session's chunk (da-h31wt).
    if keepalive {
        put(s, BUSY).await?;
    }
    let _gate = busy(s, store.apply_gate()).await?;
    let mut done = 0;
    while done < ops.len() {
        if done > 0 && keepalive {
            put(s, BUSY).await?;
        }
        // Every session of a copy runs on one thread, and a chunk applied
        // and a BUSY sent never wait: without this, one catch-up held it
        // to the end, and every other session's peer heard nothing
        // (da-h31wt).
        n0_future::future::yield_now().await;
        let chunk = &ops[done..ops.len().min(done + *size)];
        let took = n0_future::time::Instant::now();
        let applied = match store.yields() {
            false => held(store, s, store.apply(chunk)).await?,
            true => busy(s, store.apply(chunk)).await?,
        };
        *size = match store.yields() {
            true => grown(
                *size,
                (took.elapsed(), chunk.len() == *size),
                last,
                LANDS,
                MAX_CHUNK,
            ),
            false => pace(*size, took),
        };
        done += chunk.len();
        progress(chunk.len());
        for why in &applied.refused {
            eprintln!("refused from {}: {why}", rep.label);
        }
        rep.refused += applied.refused.len();
        if rep.refused_why.is_none() {
            rep.refused_why = applied.refused.into_iter().next();
        }
        (rep.held, rep.held_why) = (applied.held, applied.held_why);
        // Counted for the session that brought it.
        rep.got += split.with(|p, id| {
            p.holds = applied.held;
            p.brought(by, applied.applied);
            p.credit(id)
        });
        rep.already_had += applied.already_had;
        rep.conflicts += applied.conflicts;
    }
    Ok(())
}

/// The next chunk after one of `size` that began at `took`. A chunk that
/// does not yield holds every session's thread: sized by the clock, so a
/// slow copy's leave the others room (da-h31wt).
fn pace(size: usize, took: n0_future::time::Instant) -> usize {
    let took = took.elapsed().as_micros().max(1);
    let pace = (size as u128 * (idle() / 16).as_micros() / took).clamp(1, 2 * size as u128);
    (pace as usize).min(MAX_CHUNK)
}

/// Twice `size` while one took under `target`, at most `most`: a chunk that
/// yields is a process that commits, and a round arrives whole before it
/// applies. Each lands in seconds, so a page open a few seconds keeps what
/// it applied, where doubling regardless asked a phone for thousands of ops
/// in one process (da-vvwzl). One past it doubles too while that pays: a
/// `full` one of twice the last's ops in under half again its time, `last`,
/// or the first, with none to say. A run that costs seconds whatever it
/// brings, waiting behind a phone's panes say, held a catch-up at 64 ops a
/// chunk for good (da_1s22oxyu). Never smaller: a small process's time is
/// mostly the process (da-89ujs).
fn grown(
    size: usize,
    (took, full): (Duration, bool),
    last: &mut Option<Duration>,
    target: Duration,
    most: usize,
) -> usize {
    let pays = full && last.is_none_or(|last| took < last * 3 / 2);
    if took >= target && !pays {
        return size;
    }
    *last = Some(took);
    (2 * size).min(most)
}

/// Sign the baselines a round's ops begin with in chunks, as [`apply`]
/// applies, a [`BUSY`] after each: a bulk import's, signed in one lock,
/// sent the peer nothing past its idle timeout (da-f7mmn).
async fn sign(store: &impl Store, s: &mut SendStream, since: &Vector, n: usize) -> Result<()> {
    // Test knob: the keepalives off (the mutation control).
    let keepalive = env::<u8>("DATUM_SYNC_TEST_KEEPALIVE") != Some(0);
    let (mut size, mut signed) = (CHUNK, 0);
    loop {
        // The round's receiving half reads meanwhile.
        n0_future::future::yield_now().await;
        let took = n0_future::time::Instant::now();
        let chunk = held(store, s, store.sign(since, size)).await?;
        signed += chunk;
        store.preparing(n, signed);
        if chunk < size {
            return Ok(());
        }
        size = pace(size, took);
        if keepalive {
            put(s, BUSY).await?;
        }
    }
}

/// A session's place in its copy's [`Split`], left as it ends.
struct Splitting(String, u64);

impl Splitting {
    fn new(ep: &Endpoint) -> Self {
        let ep = ep.id().to_string();
        let id = keeper(&ep, |k| k.split.open());
        Splitting(ep, id)
    }

    fn with<T>(&self, f: impl FnOnce(&mut Split, u64) -> T) -> T {
        static START: LazyLock<n0_future::time::Instant> =
            LazyLock::new(n0_future::time::Instant::now);
        keeper(&self.0, |k| {
            k.split.now = START.elapsed();
            f(&mut k.split, self.1)
        })
    }
}

impl Drop for Splitting {
    fn drop(&mut self) {
        self.with(|s, id| s.close(id));
    }
}

/// Swap ops until neither side's vector moves, then compare state hashes.
async fn exchange(
    store: &impl Store,
    s: &mut SendStream,
    r: &mut RecvStream,
    dialer: bool,
    rep: &mut Report,
    ep: &Endpoint,
) -> Result<()> {
    let split = Splitting::new(ep);
    let size = if store.yields() { CHUNK } else { FIRST };
    let (mut last, mut quiet, mut size, mut ends) = (None, 0, size, false);
    let mut n = 0;
    // A copy asks for a round it lands in seconds, and twice the last while
    // one lands within four [`LANDS`] (da-vvwzl): a ROUND came whole before its first apply began, and a
    // page closed meanwhile kept none of it. A slow peer's stays small, and
    // a fast one brings the rest. A native join has one peer, and a ROUND.
    let sizes = rep.sizes && (store.yields() || !rep.redeemed);
    let mut asking = FIRST_ROUND.min(self::round());
    // How long the chunk and the round that last grew took.
    let (mut chunk_took, mut round_took) = (None, None);
    while quiet < MAX_ROUNDS {
        let began = n0_future::time::Instant::now();
        let most = match sizes {
            true => asking.min(rep.round),
            false => self::round(),
        };
        let heard = last.as_ref().map(|(_, t): &(Ask, Ask)| &t.vector);
        let mine = loop {
            // A peer before it is sent no `Ask`: no stub is read for it.
            let read = async {
                match rep.asks {
                    true => store.ask().await,
                    false => Ok(Ask {
                        vector: store.vector().await?,
                        ..Ask::default()
                    }),
                }
            };
            let mut mine = match rep.waits {
                true => busy(s, read).await?,
                false => read.await?,
            };
            if ends {
                break mine;
            }
            let (next, freed) = split.with(|p, id| {
                let next = p.next(id, &mine.vector, heard, most, rep.splits && sizes);
                (next, p.freed)
            });
            let round;
            (mine.part, round) = match next {
                Next::Ask(part, n) => (part, n),
                // Nothing to ask for in a while: a round for nothing. Copies
                // each waiting on the next would wait for good.
                Next::Wait if began.elapsed() > LANDS => {
                    let (base, skip) = (Vector::new(), NOTHING);
                    (Some(Part { base, skip }), most)
                }
                Next::Wait => {
                    while split.with(|p, _| p.freed) == freed && began.elapsed() <= LANDS {
                        sleep(Duration::from_millis(50)).await;
                    }
                    continue;
                }
            };
            mine.round = if sizes { round } else { 0 };
            break mine;
        };
        let began = n0_future::time::Instant::now();
        match ends {
            true => put(s, END).await?,
            false if rep.asks => put_json(s, &mine).await?,
            false => put_json(s, &mine.vector).await?,
        }
        let f = loop {
            let f = get(r, MAX_FRAME).await?;
            if f != BUSY {
                break f;
            }
        };
        // Both sides have sent this round's vector or END: both end here.
        if ends || f == END {
            break;
        }
        let theirs: Ask = match rep.asks {
            true => serde_json::from_slice(&f)?,
            false => Ask {
                vector: serde_json::from_slice(&f)?,
                ..Ask::default()
            },
        };
        rep.vector = theirs.vector.clone();
        let round = (mine, theirs);
        // Neither vector moved: the rounds asked may differ. The chunks too
        // where the copies hold the same, and nowhere else.
        let same = round.0.vector == round.1.vector;
        let held = |a: &Ask, b: &Ask| {
            a.vector == b.vector && a.provisional == b.provisional && (same || a.part == b.part)
        };
        let nothing = |a: &Ask| a.part.as_ref().is_some_and(|p| p.skip == NOTHING);
        let waiting = !same && (nothing(&round.0) || nothing(&round.1));
        if !waiting
            && last
                .as_ref()
                .is_some_and(|(m, t): &(Ask, Ask)| held(m, &round.0) && held(t, &round.1))
        {
            break;
        }
        // The most ops each side sends this round: a ROUND, or fewer where
        // the other asked for fewer. Both sides read the same two.
        let cap = |asked: usize, cap: usize| match rep.sizes && asked > 0 {
            true => asked.min(cap),
            false => cap,
        };
        let (out, into) = (
            cap(round.1.round, self::round()),
            cap(round.0.round, rep.round),
        );
        n += 1;
        // Counted as each goes, so a session cut short says what it cost.
        let (id, waits) = (&rep.id, rep.waits);
        let (sent, specs, records) = (&mut rep.sent, &mut rep.sent_specs, &mut rep.sent_records);
        let (theirs, none) = (&round.1, Runs::new());
        let send = async {
            store.preparing(n, 0);
            // A chunk is counted from its base, so no seq asked for apart shifts it.
            let ops_since = match &theirs.part {
                Some(p) => store.ops_since(id, &p.base, &none, p.skip, out),
                None => store.ops_since(id, &theirs.vector, &theirs.provisional, 0, out),
            };
            // To a peer that waits, the round's baselines are signed first,
            // a BUSY between their chunks, as the peer's ops are read.
            let ops = match waits {
                true => {
                    sign(store, s, &theirs.vector, n).await?;
                    busy(s, ops_since).await?
                }
                false => ops_since.await?,
            };
            // Read again: an import's baselines, signed just now, are in
            // no vector swapped before them (da-y8yde).
            let left = match ops.len() >= out {
                true => ops
                    .len()
                    .max(ahead(&store.vector().await?, &theirs.vector) as usize),
                false => ops.len(),
            };
            store.round(n, left);
            for (i, op) in ops.iter().enumerate() {
                put(s, op.as_bytes()).await?;
                *sent += 1;
                let (spec, record) = spec_and_record(op);
                *specs += spec as usize;
                *records += record as usize;
                store.sent(i + 1, ops.len());
            }
            put(s, b"").await?;
            Ok(ops.len())
        };
        let recv = async {
            let mut lines = Vec::new();
            loop {
                let f = get(r, MAX_FRAME).await?;
                if f.is_empty() {
                    return Ok::<_, anyhow::Error>(lines);
                }
                if f != BUSY {
                    lines.push(String::from_utf8(f)?);
                    store.got(lines.len());
                }
            }
        };
        let (ops, lines) = futures_util::future::try_join(send, recv).await?;
        // Both sides read the same two counts against the same two caps. A
        // copy before da-ymgiv says round 0 and counts every round: so must
        // this side, or the two end the session at different rounds.
        let full = rep.round > 0 && (ops >= out || lines.len() >= into);
        // A round the peer filled has more behind it, as many as its vector
        // holds past this copy's (da-dwm2y): a big catch-up says how far it
        // is in all, not in this round, nor in this session ([`Split::came`]).
        let more = rep.round > 0 && lines.len() >= into;
        let got = lines.len();
        let now = split.with(|p, id| p.came(id, lines, &round.1.vector));
        if more {
            store.more();
        }
        let had = rep.already_had;
        // How long it took to come, and to apply where its turn is now.
        let mut took = began.elapsed();
        if let Some(lines) = now {
            let sized = (&mut size, &mut chunk_took);
            apply(store, s, &lines, rep, sized, (&split, split.1)).await?;
            took = began.elapsed();
        }
        split.with(|p, id| p.filled(id, got));
        while let Some((by, lines)) = split.with(|p, id| p.turn(id)) {
            let sized = (&mut size, &mut chunk_took);
            apply(store, s, &lines, rep, sized, (&split, by)).await?;
            split.with(|p, _| p.applied());
            if by == split.1 {
                took = began.elapsed();
            }
        }
        rep.got += split.with(|p, id| p.credit(id));
        // Test knob: no end (the mutation control).
        let end = env::<u8>("DATUM_SYNC_TEST_END") != Some(0);
        // The peer filled its round, and over half of it this copy held
        // already. One new to it counts as new, applied or held waiting on an
        // op it lacks, which ended a round that held all it brought as though
        // it held it already, and the next session brought the same round
        // (da-vvwzl).
        ends = end && rep.ends && !rep.splits && more && 2 * (rep.already_had - had) > got;
        quiet += usize::from(!full && !waiting);
        last = Some(round);
        if sizes {
            let took = (took, more);
            asking = grown(asking, took, &mut round_took, 4 * LANDS, self::round());
        }
    }
    rep.got += split.with(|p, id| p.credit(id));
    // What waited may have applied in another session since.
    if split.with(|p, _| p.holds) == 0 {
        (rep.held, rep.held_why) = (0, None);
    }
    drop(split);
    // A big history hashes for minutes on each side at once (da-0mwws).
    store.verifying();
    let (hash, now) = busy(s, async {
        let hash = store.verify(&rep.id, rep.sums).await?;
        Ok((hash, store.vector().await?))
    })
    .await?;
    let mine = last.map(|round| round.0.vector).unwrap_or_default();
    let said = match now == mine {
        true => hash.clone(),
        false => format!("{MOVED}{hash}"),
    };
    // The acceptor answers only after it has read the dialer's hash, so
    // the dialer's close can never cut a frame still in flight.
    let theirs: String = if dialer {
        put_json(s, &said).await?;
        get_json(r, MAX_HELLO).await?
    } else {
        let h = get_json(r, MAX_HELLO).await?;
        put_json(s, &said).await?;
        h
    };
    let (they_moved, theirs) = theirs
        .strip_prefix(MOVED)
        .map_or((false, &theirs[..]), |h| (true, h));
    let moved = match now == mine {
        false => Some("this copy"),
        true => they_moved.then_some(rep.label.as_str()),
    };
    (rep.verified, rep.verify) = verdict(&rep.label, theirs == hash, &mine, &rep.vector, moved);
    Ok(())
}

/// A session across a sync floor between two copies that take one
/// (da-52vdj): the dialer sends the chain's records it holds, the acceptor
/// its own once it has read them, and each holds what it lacks of the
/// other's ([`Store::hold`]). No vector, no entry op and no verify: the
/// floor holds back what the ops carry, and membership is no entry. The
/// acceptor sends only after it has read, so the dialer's close cuts no
/// frame in flight.
async fn members(
    store: &impl Store,
    s: &mut SendStream,
    r: &mut RecvStream,
    dialer: bool,
) -> Result<()> {
    let theirs: Vec<String> = match dialer {
        true => {
            put_json(s, &store.records().await?).await?;
            get_json(r, MAX_FRAME).await?
        }
        false => {
            let theirs = get_json(r, MAX_FRAME).await?;
            put_json(s, &store.records().await?).await?;
            theirs
        }
    };
    // Nothing more moves on the wire: the gate is waited out in silence.
    let _gate = store.apply_gate().await?;
    store.hold(&theirs).await
}

/// A redeemer is sent the chain's records before the first round
/// (da_baqj2fba), and holds them as a join across a floor does
/// ([`Store::hold`]): its admission, and every member, are its chain to show
/// at once, where they came after the whole history. Each still applies once
/// the ops before it are here: nothing is admitted sooner, only told sooner.
/// The acceptor (`dialer` false) sends its records and reads nothing; the
/// dialer reads them and holds them under the apply gate, as an apply does.
async fn lead(
    store: &impl Store,
    s: &mut SendStream,
    r: &mut RecvStream,
    dialer: bool,
) -> Result<()> {
    if !dialer {
        return put_json(s, &store.records().await?).await;
    }
    let records: Vec<String> = get_json(r, MAX_FRAME).await?;
    let _gate = store.apply_gate().await?;
    store.hold(&records).await
}

/// How many ops `a` holds past `of`, by their vectors.
fn ahead(a: &Vector, of: &Vector) -> i64 {
    a.iter()
        .map(|(e, s)| (s - of.get(e).copied().unwrap_or(0)).max(0))
        .sum()
}

/// A session's verify, and its words. Hashes that differ are a MISMATCH only
/// over the same ops: with one copy ahead of the other they could not agree,
/// and it says who is ahead by how many ops instead. A reader ahead of a
/// member stays so, since it never relays (da-t3ey2). Nor is it one when
/// a copy, `moved`, changed after the vectors were read (da-o2arv).
fn verdict(
    label: &str,
    same: bool,
    mine: &Vector,
    theirs: &Vector,
    moved: Option<&str>,
) -> (Option<bool>, String) {
    let says = |who: &str, n: i64, of: &str| {
        let s = if n == 1 { "" } else { "s" };
        (n > 0).then(|| format!("{who} is {n} change{s} ahead of {of}"))
    };
    let apart: Vec<String> = [
        says("this copy", ahead(mine, theirs), label),
        says(label, ahead(theirs, mine), "this copy"),
    ]
    .into_iter()
    .flatten()
    .collect();
    match (apart.is_empty(), moved) {
        _ if same => (Some(true), "verify ok".into()),
        (false, _) => (None, format!("not verified: {}", apart.join(", "))),
        (true, Some(who)) => (None, format!("not verified: {who} changed as it verified")),
        (true, None) => (Some(false), "verify MISMATCH".into()),
    }
}

/// Record how a session with `id` ended. A peer that is neither a member
/// nor paired (a refused redemption) has no row to record it in. A dial
/// that reached no one ([`Failure::Unreachable`], all [`connect`] fails
/// with but another protocol) is offline: the peer is not up.
async fn record(store: &impl Store, id: &str, rep: &Result<Report>) {
    // Across a floor, what `sync status` says is the floor's words.
    let floor = rep.as_ref().ok().and_then(|r| r.floor.as_deref());
    let floor = floor.map(|why| anyhow!("{why}"));
    let (vector, verify, error, offline, told) = match rep {
        Ok(r) if floor.is_some() => (
            None,
            None,
            floor.as_ref(),
            false,
            (&r.met[..], &r.presence[..]),
        ),
        Ok(r) => (
            Some(&r.vector),
            r.verified,
            None,
            false,
            (&r.met[..], &r.presence[..]),
        ),
        Err(e) => (
            e.downcast_ref::<Lost>().map(|Lost(r, _)| &r.vector),
            None,
            Some(e),
            failure(e) == Some(Failure::Unreachable),
            (&[][..], &[][..]),
        ),
    };
    let _ = store
        .record_session(id, vector, verify, error, offline, told)
        .await;
}

/// Whether a line of `sync pipe known` is a member's word of when it
/// reached the chain (da_hovcm9gb), not an address: parsed, by its
/// `presence` key, never by the text it starts with (keys print sorted,
/// so a word's line starts with `at`).
pub fn is_presence(line: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(line).is_ok_and(|v| v.get("presence").is_some())
}

/// What a handshake passes on of [`Store::known`]: failing to read it
/// never stops a sync.
async fn known(store: &impl Store) -> (Vec<EndpointAddr>, Vec<String>) {
    let (mut known, mut presence) = store.known().await.unwrap_or_default();
    known.truncate(MAX_KNOWN);
    presence.truncate(MAX_KNOWN);
    (known, presence)
}

/// How a redeemer joins: the invite's secret, the chain it says it is in —
/// its own when it rejoins that chain (da-j8c4l), none otherwise — and the
/// chain it leaves once admitted, if it leaves one (da-h7pnc).
pub struct Redeem<'a> {
    secret: &'a str,
    chain: String,
    leaves: Option<String>,
}

/// Dial a peer, presenting `invite` if this is its redemption, sync, and
/// record how it went.
pub async fn dial(
    store: &impl Store,
    ep: &Endpoint,
    addr: EndpointAddr,
    invite: Option<&Redeem<'_>>,
    asked: Option<&Asked>,
) -> Result<Report> {
    let id = addr.id.to_string();
    // A person waiting is told of the member, so an asked dial goes on: its
    // apply takes its turn at the gate (da-ahivt).
    if asked.is_none() && store.dial_busy() {
        return Err(Failed(Failure::Refused(Why::Busy), format!("this copy {BUSY_WHY}")).into());
    }
    let rep = session(store, ep, addr, invite, asked).await;
    // Busy is no session, and nothing failed (da-h31wt).
    let busy = rep.as_ref().err().and_then(failure) == Some(Failure::Refused(Why::Busy));
    if busy {
        return rep;
    }
    record(store, &id, &rep).await;
    rep
}

/// The reason a dialer closes with when its own handshake found it busy,
/// after the acceptor welcomed it: the acceptor records nothing (da-h31wt).
const CLOSED_BUSY: &[u8] = b"busy";

/// [`CLOSED_BUSY`] on a kept connection, which a session served may share:
/// the dialer resets its stream with it, and leaves the connection open.
const RESET_BUSY: VarInt = VarInt::from_u32(1);

/// The reasons a session that gave up closes with, so the peer reads why
/// and not «closed by peer: 0» (da-s9rwd). Only the kind: the rest is in the
/// log and `sync status` of the copy that gave up.
const CLOSED_TIMED_OUT: &[u8] = b"timed out";
const CLOSED_FAILED: &[u8] = b"failed";

/// Why this copy gives up on a session, for the peer to read.
fn gave_up(e: &anyhow::Error) -> &'static [u8] {
    match failure(e) {
        Some(Failure::TimedOut) => CLOSED_TIMED_OUT,
        _ => CLOSED_FAILED,
    }
}

/// A reason on a kept connection, where a stream's reset carries a code and
/// no words.
fn reset_code(reason: &[u8]) -> VarInt {
    match reason {
        CLOSED_BUSY => RESET_BUSY,
        CLOSED_TIMED_OUT => VarInt::from_u32(2),
        CLOSED_FAILED => VarInt::from_u32(3),
        _ => VarInt::from_u32(0),
    }
}

/// End a session early: on a kept connection the stream alone.
fn end(conn: &Connection, kept: bool, s: &mut SendStream, r: &mut RecvStream, reason: &[u8]) {
    match kept {
        true => {
            let _ = s.reset(reset_code(reason));
            let _ = r.stop(reset_code(reason));
        }
        false => conn.close(0u32.into(), reason),
    }
}

/// The code the peer reset `e`'s stream with.
fn reset_of(e: &anyhow::Error) -> Option<VarInt> {
    e.chain().find_map(|e| match e.downcast_ref() {
        Some(ReadExactError::ReadError(ReadError::Reset(c))) => Some(*c),
        _ => match e.downcast_ref() {
            Some(WriteError::Stopped(c)) => Some(*c),
            _ => None,
        },
    })
}

/// Whether `e` is the peer closing with [`CLOSED_BUSY`], or its stream with
/// [`RESET_BUSY`].
fn closed_busy(e: &anyhow::Error) -> bool {
    reset_of(e) == Some(RESET_BUSY)
        || e.chain().any(|e| {
            matches!(e.downcast_ref(), Some(ConnectionError::ApplicationClosed(c)) if c.reason == CLOSED_BUSY)
        })
}

/// A session lost, where a reset's code says why the peer gave up.
fn lost(rep: Report, e: anyhow::Error) -> anyhow::Error {
    let code = reset_of(&e);
    let why = [CLOSED_TIMED_OUT, CLOSED_FAILED]
        .into_iter()
        .find(|why| Some(reset_code(why)) == code);
    let e = match why {
        Some(why) => e.context(format!("the other copy {}", String::from_utf8_lossy(why))),
        None => e,
    };
    Lost(rep, e).into()
}

/// `DATUM_SYNC_TEST_GIVE_WAY=1`, the first time this process asks.
fn give_way_once() -> bool {
    static GAVE: AtomicBool = AtomicBool::new(false);
    env::<u8>("DATUM_SYNC_TEST_GIVE_WAY") == Some(1) && !GAVE.swap(true, Relaxed)
}

/// Why a copy applying another session's ops refuses one more.
const BUSY_WHY: &str = "is busy applying another sync's changes; it syncs again once done";

/// Why one of two sessions between the same copies at once gives way.
/// datum.day reads a dial given way by these words too (`CARRIED` in
/// `web/src/lib/sync.ts`, da-vjhju): reworded, its first sync stops waiting.
const CARRIED_WHY: &str = "is in a session with this copy already";

/// This process, as its handshakes name it (da-vvwzl): a peer reloaded or
/// restarted says another, so a session its process before left open is
/// dead, though its connection has not yet timed out.
fn boot() -> &'static str {
    static BOOT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BOOT.get_or_init(|| {
        // No clock, no name: a handshake naming none supersedes nothing.
        since_epoch().map_or(String::new(), |d| format!("{:x}", d.as_nanos()))
    })
}

/// A session this process runs, dialed or served: this copy, the peer, the
/// peer's [`boot`] and the connection. Every session of a copy runs on one
/// thread (a [`Store`] is not `Send`): a registry per thread would see none
/// of another's sessions, and supersede none.
type Live = (u64, String, String, String, Connection);

thread_local! {
    static LIVE: std::cell::RefCell<(u64, Vec<Live>)> = const { std::cell::RefCell::new((0, Vec::new())) };
}

/// A session in [`LIVE`] while it runs.
struct Running(u64);

impl Running {
    fn new(ep: &Endpoint, peer: &str, boot: &str, conn: &Connection) -> Self {
        LIVE.with(|l| {
            let (n, live) = &mut *l.borrow_mut();
            *n += 1;
            live.push((
                *n,
                ep.id().to_string(),
                peer.into(),
                boot.into(),
                conn.clone(),
            ));
            Running(*n)
        })
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        LIVE.with(|l| l.borrow_mut().1.retain(|s| s.0 != self.0));
    }
}

/// Close each session this copy holds with `peer` that the peer's process
/// before `boot` ran, a page since reloaded, and wait until each has ended:
/// a reopen supersedes its own stale session, and never runs beside it
/// (da-vvwzl). None when there was none; whether each ended in time.
async fn supersede(ep: &Endpoint, peer: &str, boot: &str) -> Option<bool> {
    let local = ep.id().to_string();
    let stale = |s: &Live| {
        s.1 == local && s.2 == peer && !s.3.is_empty() && !boot.is_empty() && s.3 != boot
    };
    let found = LIVE.with(|l| {
        let live = l.borrow();
        live.1
            .iter()
            .filter(|s| stale(s))
            .for_each(|s| s.4.close(0u32.into(), b"superseded"));
        live.1.iter().any(stale)
    });
    if !found {
        return None;
    }
    let began = Instant::now();
    while LIVE.with(|l| l.borrow().1.iter().any(stale)) {
        if began.elapsed() > idle() / 4 {
            return Some(false);
        }
        sleep(Duration::from_millis(20)).await;
    }
    Some(true)
}

async fn session(
    store: &impl Store,
    ep: &Endpoint,
    addr: EndpointAddr,
    invite: Option<&Redeem<'_>>,
    asked: Option<&Asked>,
) -> Result<Report> {
    ensure!(addr.id != ep.id(), COPY);
    let id = addr.id.to_string();
    let left = invite.and_then(|r| r.leaves.clone());
    let holds = match invite {
        Some(_) => store.holds().await?,
        None => 0,
    };
    let order = match invite {
        Some(_) => None,
        None => store.wipe_order(&id).await?,
    };
    // Neither a redeemer nor a copy ordered to delete itself is told
    // where the members are (da-in2vl).
    let (known, presence) = match (invite, &order) {
        (None, None) => self::known(store).await,
        _ => Default::default(),
    };
    let mut hello = Hello {
        label: store.label(),
        addr: ep.addr(),
        invite: invite.map(|r| r.secret.to_string()),
        chain: invite.map(|r| r.chain.clone()),
        holds,
        proves: invite.is_none(),
        typed: true,
        busy: true,
        known,
        presence,
        round: round(),
        waits: true,
        ends: true,
        sums: true,
        asks: asks(),
        keeps: true,
        obeys: true,
        wipe: order.clone().unwrap_or_default(),
        crosses: true,
        boot: boot().into(),
        sizes: true,
        leads: true,
        splits: true,
        version: store.version(),
    };
    // The connection kept from an earlier session with the peer, while it
    // is open (da-3jcth): one that died meanwhile costs the stream it fails
    // on, and then a fresh connect.
    let (conn, using, mut s, mut r, mut reply) = loop {
        let mut using = take(ep, &id);
        let conn = match using.as_ref().map(|kept| kept.conn.clone()) {
            Some(conn) => {
                store.reached(&conn, true);
                conn
            }
            None => {
                let limit = asked.map_or_else(dial_limit, Asked::left);
                let conn = connect(ep, addr.clone(), ALPN, limit).await?;
                // As far as it has got: one of [`bind_now`] may name no relay
                // yet, and the peer then keeps the one it held (da-d750q).
                hello.addr = ep.addr();
                // A connect can take seconds, and a session the peer dialed
                // meanwhile may have left one kept: this session runs on
                // that, and this closes as busy (da-qv0do).
                using = take(ep, &id);
                match &using {
                    Some(kept) => {
                        conn.close(0u32.into(), CLOSED_BUSY);
                        store.reached(&kept.conn, true);
                        kept.conn.clone()
                    }
                    None => {
                        store.reached(&conn, false);
                        conn
                    }
                }
            }
        };
        let opened = async {
            let (mut s, mut r) = conn.open_bi().await?;
            put_json(&mut s, &hello).await?;
            let first = get(&mut r, MAX_FRAME).await?;
            Ok::<_, anyhow::Error>((s, r, first))
        };
        // A kept connection's first reply is how the peer is reached: one
        // gone since waits the dial's limit, not the session's (da-c6v27);
        // asked, half of it, the rest being the fresh connect's.
        let opened = match using {
            Some(_) => {
                let limit = asked.map_or_else(dial_limit, |a| a.limit / 2);
                within_of(limit, opened).await
            }
            None => opened.await,
        };
        // Reached, a peer that is busy says so before its reply: that takes
        // as long as it takes, and an invite given up on was used (da_vyivb6v4).
        // `get_json` skips every BUSY after the first.
        let opened = match opened {
            Ok((s, mut r, first)) if first == BUSY => {
                let reply = get_json(&mut r, MAX_FRAME).await;
                reply.map(|reply: Reply| (s, r, reply))
            }
            Ok((s, r, first)) => serde_json::from_slice(&first)
                .map(|reply| (s, r, reply))
                .map_err(Into::into),
            Err(e) => Err(e),
        };
        match opened {
            Ok((s, r, reply)) => break (conn, using, s, r, reply),
            Err(_) if using.is_some() => conn.close(0u32.into(), b"stale"),
            Err(e) => {
                conn.close(0u32.into(), gave_up(&e));
                return Err(e);
            }
        }
    };
    let kept = using.is_some();
    let end =
        |s: &mut SendStream, r: &mut RecvStream, reason: &[u8]| end(&conn, kept, s, r, reason);
    if hello.proves && matches!(reply, Reply::Prove) {
        let proved = async {
            put_json(&mut s, &store.records().await?).await?;
            get_json(&mut r, MAX_FRAME).await
        }
        .await;
        reply = match proved {
            Ok(reply) => reply,
            Err(e) => {
                end(&mut s, &mut r, gave_up(&e));
                return Err(e);
            }
        };
    }
    // Refused, with the chain's order that this copy delete itself: it
    // answers whether it did, and reads on until the member has read it.
    if let Reply::Wipe(records) = &reply {
        let did = store.wipe(&id, records).await?;
        put_json(&mut s, &did.is_some()).await?;
        let _ = timeout(Duration::from_secs(5), r.read_to_end(0)).await;
        end(&mut s, &mut r, b"refused");
        let why = did.unwrap_or_else(|| {
            "its records hold no order naming this copy that this copy's chain takes".into()
        });
        return Err(Failed(
            Failure::Refused(Why::NotMember),
            format!("refused by {}: {why}", short(&id)),
        )
        .into());
    }
    let (carried, _running, leads, splitting);
    let (label, added, met, round, waits, ends, sums, asks, keeps, crossing, sizes) = match reply {
        Reply::Welcome {
            label,
            addr,
            known,
            presence,
            round,
            waits,
            ends,
            sums,
            asks,
            keeps,
            crosses,
            boot: theirs,
            sizes,
            leads: led,
            splits,
            version,
        } => {
            (leads, splitting) = (led, splits);
            // Across a sync floor no entry op moves either way (da-ryhmi),
            // and membership does (da-52vdj): this copy's handshake records
            // the peer, a redeemer as joining through it, and then the two
            // swap the chain's records alone ([`members`]). An acceptor that
            // does not say it `crosses` welcomed reading no floors, having
            // admitted this copy already: it is sent nothing, and closed
            // with `refused` once this copy has recorded it.
            let crossing = below_floor((&hello.version, &hello.label), (&version, &label))
                .map(|(why, _)| (why, crosses));
            // Test knob: a redeem's dial, once welcomed, gives way once, as a
            // page's does to a session served meanwhile (da-gvia0): the
            // member has admitted it, and this copy has not heard (da-6ziyj).
            if invite.is_some() && give_way_once() {
                end(&mut s, &mut r, CLOSED_BUSY);
                let why = format!("gave way to the session {label} dialed meanwhile");
                return Err(Failed(Failure::Refused(Why::Busy), why).into());
            }
            // Welcomed, it holds no order that it delete itself: a datum
            // before it, or a chain that does not take this copy's records.
            // Nothing is sent to a copy the chain expelled.
            if order.is_some() {
                end(&mut s, &mut r, b"refused");
                bail!("{label} was ordered to delete its copy, and did not: is its datum older?");
            }
            // Two copies that dialed each other at once (da-vj3ly): the
            // lower endpoint id's session carries both ways, and the other
            // copy closes its own as busy, which neither side records.
            // Past here this one carries, and the peer's dial, if it comes
            // only now, is refused as busy (da-mghh3).
            if invite.is_none() && store.serves(&id) && ep.id().to_string() > id {
                end(&mut s, &mut r, CLOSED_BUSY);
                return Err(closed_carried(&label));
            }
            carried = Served::new(store, &id, true);
            // A session the peer's process before this one dialed, still
            // served here, ends first (da-vvwzl).
            supersede(ep, &id, &theirs).await;
            _running = Running::new(ep, &id, &theirs, &conn);
            // Its own handshake may refuse too (a paused copy): only then
            // does it leave. Given the invite, it marks where this copy was
            // admitted, so a join cut short before any op applies resumes
            // there (da-38eye).
            let admitted = async {
                let handshake = store.handshake(
                    &id,
                    &label,
                    &addr,
                    invite.map(|r| r.secret),
                    None,
                    0,
                    &version,
                    None,
                    true,
                );
                // The acceptor skips a BUSY ahead of the first round's request.
                let added = match crossing.is_none() && waits {
                    true => busy(&mut s, handshake).await?,
                    false => handshake.await?,
                };
                if left.is_some() {
                    store.leave(false).await?;
                }
                Ok::<_, anyhow::Error>(added)
            };
            match admitted.await {
                Ok(added) => (
                    label,
                    added,
                    (known, presence),
                    round,
                    waits,
                    ends,
                    sums,
                    asks,
                    keeps,
                    crossing,
                    sizes,
                ),
                Err(e) => {
                    let busy = e
                        .downcast_ref::<Refusal>()
                        .is_some_and(|r| r.0 == Why::Busy);
                    end(&mut s, &mut r, if busy { CLOSED_BUSY } else { b"refused" });
                    return Err(e);
                }
            }
        }
        Reply::Refused(why) => {
            end(&mut s, &mut r, b"refused");
            return Err(refused(why, None));
        }
        Reply::Refusal { why, kind } => {
            end(&mut s, &mut r, b"refused");
            if kind == Why::Wiped {
                store.wiped(&id).await?;
            }
            return Err(refused(why, Some(kind)));
        }
        Reply::Prove | Reply::Wipe(_) => {
            bail!("{} asked for what it was not offered", short(&id))
        }
    };
    let mut rep = Report::new(label, id, added, invite.is_some(), met.0);
    rep.presence = met.1;
    rep.round = round;
    rep.waits = waits;
    rep.ends = ends;
    rep.sums = sums;
    rep.asks = asks && self::asks();
    rep.sizes = sizes && rep.asks;
    rep.splits = splitting && rep.sizes;
    // The floor's words, and whether the acceptor takes the records alone.
    if let Some((why, crosses)) = crossing {
        let done = match crosses {
            true => members(store, &mut s, &mut r, true).await,
            false => Ok(()),
        };
        drop(carried);
        match (&done, crosses) {
            (Err(e), _) => end(&mut s, &mut r, gave_up(e)),
            (Ok(()), false) => end(&mut s, &mut r, b"refused"),
            (Ok(()), true) if kept => drop(s.finish()),
            (Ok(()), true) => conn.close(0u32.into(), b"done"),
        }
        done?;
        if let (Some(old), Ok(Some((new, _)))) = (left, store.chain().await) {
            rep.left = Some((old, new));
        }
        (rep.route, rep.rtt_ms) = route(&conn).unzip();
        rep.kept = kept;
        rep.floor = Some(crossed(&why));
        return Ok(rep);
    }
    let done = async {
        if invite.is_some() && leads {
            lead(store, &mut s, &mut r, true).await?;
        }
        exchange(store, &mut s, &mut r, true, &mut rep, ep).await
    }
    .await;
    let gave = done.as_ref().is_err_and(|e| store.gives_way(e));
    match &done {
        Err(_) if gave => end(&mut s, &mut r, CLOSED_BUSY),
        Err(e) => end(&mut s, &mut r, gave_up(e)),
        Ok(()) => {}
    }
    drop(carried);
    if let (Some(old), Ok(Some((new, _)))) = (left, store.chain().await) {
        rep.left = Some((old, new));
    }
    (rep.route, rep.rtt_ms) = route(&conn).unzip();
    rep.kept = using.is_some();
    // The acceptor keeps the connection once this stream ends (`serve`).
    // A SendStream finishes as it drops, too; said here so nothing relies on it.
    if done.is_ok() {
        let _ = s.finish();
    }
    match (&using, keeps && done.is_ok()) {
        (Some(_), _) => {}
        (None, true) => keep(ep, &conn),
        (None, false) if done.is_ok() => conn.close(0u32.into(), b"done"),
        (None, false) => {}
    }
    match done {
        Ok(()) => Ok(rep),
        Err(e) if gave => {
            let why = format!("{} ({})", rep.label, short(&rep.id));
            Err(e.context(Failed(Failure::Refused(Why::Busy), why)))
        }
        // The peer gave way to a write holding its file.
        Err(e) if closed_busy(&e) => {
            let why = format!("{}: {e:#}", rep.label);
            Err(Failed(Failure::Refused(Why::Busy), why).into())
        }
        Err(e) => Err(lost(rep, e)),
    }
}

// ─── Kept connections ───────────────────────────────────────────────────────

/// How long a connection is kept once no session runs on it (da-3jcth):
/// three of datum.day's 30-s pulls (`PULL_MS` in `web/src/lib/sync.ts`), so
/// a page's connection to a peer online stays open through a pull skipped
/// while another session ran, and a write's push finds it there.
const KEEP: Duration = Duration::from_secs(90);

/// A connection kept to a peer: how many sessions run on it, and when the
/// last one ended.
struct Kept {
    conn: Connection,
    open: usize,
    since: Instant,
}

/// One endpoint's kept connections by peer, and the sessions their peers
/// opened on them, waiting for [`accept`].
#[derive(Default)]
struct Keeper {
    kept: BTreeMap<String, Kept>,
    arrived: VecDeque<Arriving>,
    notify: Arc<tokio::sync::Notify>,
    /// Bound with relays to reach: its home relay's status, empty, says none
    /// was reached and not that there are none (da-bwi3a).
    relayed: bool,
    /// Each home relay whose last attempt failed, until it connects.
    relay_failed: BTreeSet<String>,
    /// What its sessions share of a catch-up.
    split: Split,
}

/// Every endpoint's [`Keeper`], by its id. One is never removed: a running
/// [`accept`] waits on its `notify`, and a process binds a few endpoints in
/// its life (a page one per database and key), so what stays is bounded.
static KEEPERS: Mutex<BTreeMap<String, Keeper>> = Mutex::new(BTreeMap::new());

fn keeper<T>(ep: &str, f: impl FnOnce(&mut Keeper) -> T) -> T {
    f(KEEPERS.lock().unwrap().entry(ep.to_string()).or_default())
}

/// `conn`'s entry, if it is the one kept to its peer.
fn kept<'a>(k: &'a mut Keeper, conn: &Connection) -> Option<&'a mut Kept> {
    let kept = k.kept.get_mut(&conn.remote_id().to_string())?;
    (kept.conn.stable_id() == conn.stable_id()).then_some(kept)
}

/// A session on a kept connection, counted open in its [`Kept`]: the
/// connection is idle again once it drops.
pub struct Using {
    ep: String,
    conn: Connection,
}

impl Using {
    fn new(k: &mut Keeper, ep: &str, conn: &Connection) -> Self {
        if let Some(kept) = kept(k, conn) {
            kept.open += 1;
        }
        Using {
            ep: ep.to_string(),
            conn: conn.clone(),
        }
    }
}

impl Drop for Using {
    fn drop(&mut self) {
        keeper(&self.ep, |k| {
            if let Some(kept) = kept(k, &self.conn) {
                kept.open -= 1;
                kept.since = Instant::now();
            }
        })
    }
}

/// The connection kept to `peer`, unless it has closed.
fn take(ep: &Endpoint, peer: &str) -> Option<Using> {
    let id = ep.id().to_string();
    keeper(&id, |k| {
        let conn = k.kept.get(peer)?.conn.clone();
        conn.close_reason()
            .is_none()
            .then(|| Using::new(k, &id, &conn))
    })
}

/// Keep `conn` once a session both sides keep has ended on it, for the
/// next: dialed on it, or served as its peer opens a stream. One already
/// kept to the peer with a session on it stays, and this one closes.
fn keep(ep: &Endpoint, conn: &Connection) {
    let id = ep.id().to_string();
    let fresh = keeper(&id, |k| {
        if kept(k, conn).is_some() {
            return Some(false);
        }
        let peer = conn.remote_id().to_string();
        if let Some(old) = k.kept.get(&peer) {
            if old.open > 0 && old.conn.close_reason().is_none() {
                return None;
            }
            old.conn.close(0u32.into(), b"done");
        }
        let since = Instant::now();
        let conn = conn.clone();
        k.kept.insert(
            peer,
            Kept {
                conn,
                open: 0,
                since,
            },
        );
        Some(true)
    });
    match fresh {
        Some(true) => drop(n0_future::task::spawn(forward(id, conn.clone()))),
        Some(false) => {}
        None => conn.close(0u32.into(), b"done"),
    }
}

/// Hand [`accept`] each session `conn`'s peer opens on it, until the
/// connection closes: most often here, once no session has run on it for
/// [`KEEP`], or by the peer, or with its endpoint.
async fn forward(ep: String, conn: Connection) {
    loop {
        let idle = keeper(&ep, |k| kept(k, &conn).map(|k| (k.open, k.since.elapsed())));
        let Some((open, idle)) = idle else { break };
        let wait = if open > 0 {
            KEEP
        } else {
            KEEP.saturating_sub(idle)
        };
        if wait.is_zero() {
            conn.close(0u32.into(), b"idle");
            break;
        }
        match timeout(wait, conn.accept_bi()).await {
            Ok(Ok((s, r))) => keeper(&ep, |k| {
                let using = Using::new(k, &ep, &conn);
                k.arrived.push_back(Arriving::Kept(using, s, r));
                k.notify.notify_one();
            }),
            Ok(Err(_)) => break,
            Err(_) => {}
        }
    }
    keeper(&ep, |k| {
        if kept(k, &conn).is_some() {
            k.kept.remove(&conn.remote_id().to_string());
        }
    });
}

/// A session to [`serve`]: a connection a peer dialed, or a stream it
/// opened on one kept from an earlier session (da-3jcth).
pub enum Arriving {
    Dialed(Box<Incoming>),
    Kept(Using, SendStream, RecvStream),
}

/// The next session to serve; none once `ep` has closed.
pub async fn accept(ep: &Endpoint) -> Option<Arriving> {
    let id = ep.id().to_string();
    let notify = keeper(&id, |k| Arc::clone(&k.notify));
    loop {
        if let Some(arrived) = keeper(&id, |k| k.arrived.pop_front()) {
            return Some(arrived);
        }
        let (dialed, notified) = (pin!(ep.accept()), pin!(notify.notified()));
        if let Either::Left((incoming, _)) = select(dialed, notified).await {
            return incoming.map(|i| Arriving::Dialed(Box::new(i)));
        }
    }
}

/// The path a connection sends on, direct to an address or relayed, and its
/// round trip in ms.
fn route(conn: &Connection) -> Option<(String, u64)> {
    let paths = conn.paths();
    let path = paths.iter().find(|p| p.is_selected())?;
    let to = match path.remote_addr() {
        TransportAddr::Ip(a) => format!("direct {a}"),
        TransportAddr::Relay(url) => format!("relayed via {url}"),
        other => other.to_string(),
    };
    Some((to, path.rtt().as_millis() as u64))
}

/// What a `sync diff` with one peer found.
pub struct Diffed {
    /// How many entries were compared: those either copy holds.
    pub entries: usize,
    /// Per entry that differs, what this copy holds and what the peer does
    /// ([`Store::held`]), in one order.
    pub mine: Vec<serde_json::Value>,
    pub theirs: Vec<serde_json::Value>,
}

/// Ask the peer at `addr` what it holds where it differs from this copy
/// (da-n0ruf). The peer admits a member as it does for a sync; nothing is
/// applied on either side.
pub async fn diff(store: &impl Store, ep: &Endpoint, addr: EndpointAddr) -> Result<Diffed> {
    ensure!(addr.id != ep.id(), COPY);
    let id = addr.id.to_string();
    let conn = connect(ep, addr, DIFF, dial_limit()).await?;
    let (mut s, mut r) = conn.open_bi().await?;
    let hello = Hello {
        label: store.label(),
        addr: ep.addr(),
        invite: None,
        chain: None,
        holds: 0,
        proves: false,
        known: Vec::new(),
        presence: Vec::new(),
        typed: true,
        busy: true,
        round: 0,
        waits: false,
        ends: false,
        sums: true,
        asks: false,
        keeps: false,
        obeys: false,
        wipe: Vec::new(),
        crosses: false,
        boot: String::new(),
        sizes: false,
        leads: false,
        splits: false,
        version: store.version(),
    };
    put_json(&mut s, &hello).await?;
    match get_json(&mut r, MAX_HELLO).await? {
        Reply::Welcome { .. } => {}
        Reply::Refused(why) => return Err(refused(why, None)),
        Reply::Refusal { why, kind } => return Err(refused(why, Some(kind))),
        Reply::Prove | Reply::Wipe(_) => {
            bail!("{} asked for what it was not offered", short(&id))
        }
    }
    let (hash, mine) = store.digest(&id).await?;
    put_json(&mut s, &hash).await?;
    let theirs: Option<Digest> = get_json(&mut r, MAX_FRAME).await?;
    let theirs = theirs.as_ref().unwrap_or(&mine);
    let all: std::collections::BTreeSet<&String> = mine.keys().chain(theirs.keys()).collect();
    let differs = |h: &&&String| mine.get(**h) != theirs.get(**h);
    let hids: Vec<String> = all.iter().filter(differs).map(|h| (*h).clone()).collect();
    put_json(&mut s, &hids).await?;
    let theirs = get_json(&mut r, MAX_FRAME).await?;
    conn.close(0u32.into(), b"done");
    Ok(Diffed {
        entries: all.len(),
        mine: store.held(&id, &hids).await?,
        theirs,
    })
}

/// Connect to `addr` over `alpn`, or say why not.
async fn connect(
    ep: &Endpoint,
    addr: EndpointAddr,
    alpn: &[u8],
    limit: Duration,
) -> Result<Connection> {
    let id = addr.id.to_string();
    let addr = if BROWSER { undotted_addr(addr) } else { addr };
    within_of(limit, async { Ok(ep.connect(addr, alpn).await?) })
        .await
        .map_err(|e| match other_protocol(&e) {
            true => Failed(Failure::Protocol, format!("{}: {OTHER}", short(&id))).into(),
            false => unreachable(ep, &id, e),
        })
}

/// What two copies that speak different ALPNs are told, on either side.
const OTHER: &str =
    "that copy speaks another version of datum sync than this one: update datum on one of them";

/// TLS's `no_application_protocol` alert: the other copy offered or served
/// no ALPN this one speaks.
fn other_protocol(e: &anyhow::Error) -> bool {
    let alert = TransportErrorCode::crypto(120);
    e.chain().any(|e| match e.downcast_ref() {
        Some(ConnectionError::ConnectionClosed(c)) => c.error_code == alert,
        Some(ConnectionError::TransportError(t)) => t.code == alert,
        _ => false,
    })
}

/// Why a dial reached no one, and what to do about it (da-shfv4): this
/// copy's own relay is down, the other copy is not running, or the relay is
/// still connecting, which says neither: a dial goes before the relay is up
/// (da-75rbi), so only a failure iroh saw blames the relay (da-2vx8s). So too a
/// copy that has reached no relay: iroh chooses a home relay only from a net
/// report that reached one, so it may be offline or only not there yet
/// (da-bwi3a). Each is [`Failure::Unreachable`], which `redeem` reads as «try
/// the next address».
fn unreachable(ep: &Endpoint, id: &str, e: anyhow::Error) -> anyhow::Error {
    let relays = ep.home_relay_status().get();
    let id = short(id);
    let other = "is the other copy running? A terminal syncs while its sync daemon runs \
                 (`datum sync daemon status`), datum.day while a tab is open on the database";
    let why = match relays.first() {
        Some(r) if !relays.iter().any(|r| r.is_connected()) => {
            let url = r.url();
            let failed = keeper(&ep.id().to_string(), |k| {
                relays.iter().all(|r| {
                    r.last_error().is_some() || k.relay_failed.contains(&r.url().to_string())
                })
            });
            if failed {
                format!("could not reach {id}: this copy is not connected to its relay ({url}); is it online?")
            } else {
                format!(
                    "could not reach {id}: {e}; this copy is still connecting to its relay \
                     ({url}), so it may be the one offline. If not, {other}"
                )
            }
        }
        None if keeper(&ep.id().to_string(), |k| k.relayed) => format!(
            "could not reach {id}: {e}; this copy has reached no relay, so it may be the one \
             offline. If not, {other}"
        ),
        _ => format!("could not reach {id}: {e}; {other}"),
    };
    Failed(Failure::Unreachable, why).into()
}

/// An incoming connection, or why it failed.
async fn accepted(incoming: Incoming) -> Result<Connection> {
    incoming.await.map_err(|e| match anyhow!(e) {
        e if other_protocol(&e) => anyhow!("a copy dialed this one, and {OTHER}"),
        e => e,
    })
}

/// Answer one session [`accept`] gave: a peer, or the redemption of an
/// invite. `peer` is set to who dialed, once its connection is up: an error
/// names no one.
pub async fn serve(
    store: &impl Store,
    ep: &Endpoint,
    arriving: Arriving,
    peer: &mut Option<String>,
) -> Result<Report> {
    let (conn, kept) = match arriving {
        Arriving::Dialed(incoming) => (accepted(*incoming).await?, None),
        Arriving::Kept(using, s, r) => (using.conn.clone(), Some((using, s, r))),
    };
    *peer = Some(conn.remote_id().to_string());
    let fresh = kept.is_none();
    let rep = answer(store, ep, &conn, kept).await;
    // No-op where a path already closed it, or the peer did.
    if let (true, Err(e)) = (fresh, &rep) {
        conn.close(0u32.into(), gave_up(e));
    }
    rep
}

async fn answer(
    store: &impl Store,
    ep: &Endpoint,
    conn: &Connection,
    kept: Option<(Using, SendStream, RecvStream)>,
) -> Result<Report> {
    let id = conn.remote_id().to_string();
    // Taken with the mark, so the peer's own dial past its handshake
    // (`carries`) and this session (`serves`) never both go on (da-mghh3).
    let carried = store.carries(&id);
    let _served = Served::new(store, &id, false);
    // Test knob: this copy slow, as on a loaded box (datum-sync's `push`
    // waits it too): a session it serves lasts long enough that its own
    // dial meets it (da-le37o).
    if let Some(ms) = env("DATUM_SYNC_TEST_LATE_MS") {
        sleep(Duration::from_millis(ms)).await;
    }
    let (using, mut s, mut r) = match kept {
        Some((using, s, r)) => (Some(using), s, r),
        None => {
            // A dialer that found a connection kept meanwhile closes this
            // one as busy, before any stream (da-qv0do).
            let (s, r) = within(async { Ok(conn.accept_bi().await?) })
                .await
                .map_err(|e| match closed_busy(&e) {
                    true => Failed(
                        Failure::Refused(Why::Busy),
                        format!("{}: {e:#}", short(&id)),
                    )
                    .into(),
                    false => e,
                })?;
            (None, s, r)
        }
    };
    // A member's hello may carry an order to delete this copy, as the
    // chain's records.
    let max = match store.admitted(&id).await? {
        true => MAX_FRAME,
        false => MAX_RECORDS,
    };
    let hello: Hello = get_json(&mut r, max).await?;
    // A session the dialer's process before this one left open here, dialed
    // or served, ends first (da-vvwzl): a page reloaded dials again long
    // before that connection times out, and was refused as carried until it
    // did. One that will not end in time stands, and refuses this.
    let carried = match supersede(ep, &id, &hello.boot).await {
        Some(true) => store.carries(&id),
        Some(false) => true,
        None => carried,
    };
    let _running = Running::new(ep, &id, &hello.boot, conn);
    if hello.splits {
        put(&mut s, BUSY).await?;
    }
    // A diff admits no one: it answers a member this copy holds, redeems
    // no invite, and asks for no records to admit one it has not heard of.
    let diff = conn.alpn() == DIFF;
    // An order that this copy delete itself (da-n0uj1.6): carried out once
    // its own chain takes it, and said. Otherwise the session goes on, and
    // the dialer ends it once welcomed.
    // A copy applying refuses as busy first, as it does any session.
    if !hello.wipe.is_empty() && !diff && !store.applying() {
        if let Some(why) = store.wipe(&id, &hello.wipe).await? {
            let reply = Reply::Refusal {
                why: why.clone(),
                kind: Why::Wiped,
            };
            put_json(&mut s, &reply).await?;
            // Until the member has read it, on a kept connection too: this
            // copy's run stops once its key changed, and its process with it.
            let _ = timeout(Duration::from_secs(5), async {
                match using {
                    Some(_) => drop(r.read_to_end(0).await),
                    None => drop(conn.closed().await),
                }
            })
            .await;
            let why = format!("{why}: {} ({}) carried the order", hello.label, short(&id));
            return Err(Failed(Failure::Refused(Why::Wiped), why).into());
        }
    }
    // Either copy below the other's sync floor (da-ryhmi): no entry op
    // moves. A dialer that `crosses` is admitted and swaps the chain's
    // records alone ([`members`], da-52vdj); one before it is refused
    // before the store's handshake, which writes, as either side: it would
    // go on to send its ops.
    let mine = store.version();
    // Test knob: an acceptor from before floors (da-ryhmi), which reads none
    // and welcomes into a sync, as datum's release at schema 68 does.
    let before = env::<u8>("DATUM_SYNC_TEST_BEFORE_FLOORS") == Some(1);
    let floor =
        below_floor((&mine, &store.label()), (&hello.version, &hello.label)).filter(|_| !before);
    if let Some((here, there)) = floor.clone().filter(|_| diff || !hello.crosses) {
        put_json(&mut s, &Reply::refusal(&hello, Why::Upgrade, there)).await?;
        if using.is_none() {
            let _ = timeout(Duration::from_secs(5), conn.closed()).await;
        }
        return Err(Failed(Failure::Refused(Why::Upgrade), here).into());
    }
    let mut records: Option<Vec<String>> = None;
    let verdict = loop {
        let verdict = match conn.remote_id() == ep.id() {
            true => Err((Why::Other, anyhow!(COPY))),
            // Before the busy verdict: the session this copy holds may be its
            // dial to that peer, which carries both ways (da-gvia0).
            false if !diff && carried && hello.busy => Err((Why::Busy, anyhow!(CARRIED_WHY))),
            false if !diff && store.applying() => Err((Why::Busy, anyhow!(store.busy_why()))),
            false => {
                let handshake = store.handshake(
                    &id,
                    &hello.label,
                    &hello.addr,
                    hello.invite.as_deref().filter(|_| !diff),
                    hello.chain.as_deref(),
                    hello.holds,
                    &hello.version,
                    records.as_deref(),
                    false,
                );
                match hello.splits {
                    true => busy(&mut s, handshake).await,
                    false => handshake.await,
                }
                .map_err(|e| (e.downcast_ref::<Refusal>().map_or(Why::Other, |r| r.0), e))
            }
        };
        // A member this copy has not heard of shows that it is one, once.
        match verdict {
            Err((Why::NotMember, _)) if hello.proves && !diff && records.is_none() => {
                put_json(&mut s, &Reply::Prove).await?;
                records = Some(get_json(&mut r, MAX_RECORDS).await?);
            }
            verdict => break verdict,
        }
    };
    let known = match verdict {
        Ok(added) => !added,
        Err((kind, e)) => {
            // The chain ordered the dialer to delete its copy: it is told
            // so, and answers whether it did (da-n0uj1.6).
            let order = match kind == Why::NotMember && hello.obeys && !diff {
                true => store.wipe_order(&id).await?,
                false => None,
            };
            if let Some(records) = order {
                put_json(&mut s, &Reply::Wipe(records)).await?;
                let did: bool = get_json(&mut r, MAX_HELLO).await?;
                if did {
                    store.wiped(&id).await?;
                }
                let _ = s.finish();
                if using.is_none() {
                    let _ = timeout(Duration::from_secs(5), conn.closed()).await;
                }
                let why = format!(
                    "refused {} ({}), ordered to delete its copy: it {}",
                    hello.label,
                    short(&id),
                    if did { "did" } else { "did not" }
                );
                return Err(e.context(Failed(Failure::Refused(kind), why)));
            }
            let reply = Reply::refusal(&hello, kind, format!("{e:#}"));
            put_json(&mut s, &reply).await?;
            // On a kept connection the dialer ends the stream alone.
            if using.is_none() {
                let _ = timeout(Duration::from_secs(5), conn.closed()).await;
            }
            // The store's error stays its cause, for a caller to read.
            let why = format!("refused {} ({})", hello.label, short(&id));
            return Err(e.context(Failed(Failure::Refused(kind), why)));
        }
    };
    let known_now = async { Ok(self::known(store).await) };
    let (addrs, presence) = match hello.splits {
        true => busy(&mut s, known_now).await?,
        false => known_now.await?,
    };
    let welcome = Reply::Welcome {
        label: store.label(),
        addr: ep.addr(),
        known: addrs,
        presence,
        round: round(),
        waits: true,
        ends: true,
        sums: true,
        asks: asks(),
        keeps: true,
        crosses: !before,
        boot: boot().into(),
        sizes: true,
        leads: true,
        splits: true,
        version: store.version(),
    };
    put_json(&mut s, &welcome).await?;
    let redeemed = hello.invite.is_some() && !diff;
    let mut rep = Report::new(hello.label, id.clone(), !known, redeemed, hello.known);
    rep.presence = hello.presence;
    rep.round = hello.round;
    rep.waits = hello.waits;
    rep.ends = hello.ends;
    rep.sums = hello.sums;
    rep.asks = hello.asks && asks();
    rep.sizes = hello.sizes && rep.asks;
    rep.splits = hello.splits && rep.sizes;
    rep.kept = using.is_some();
    rep.rtt_ms = route(conn).map(|(_, ms)| ms);
    if diff {
        let theirs: String = get_json(&mut r, MAX_HELLO).await?;
        let (hash, digest) = store.digest(&id).await?;
        put_json(&mut s, &(theirs != hash).then_some(digest)).await?;
        let hids: Vec<String> = get_json(&mut r, MAX_FRAME).await?;
        put_json(&mut s, &store.held(&id, &hids).await?).await?;
        let _ = timeout(Duration::from_secs(5), conn.closed()).await;
        rep.diffed = true;
        return Ok(rep);
    }
    if let Some((here, _)) = floor {
        let done = members(store, &mut s, &mut r, false).await.map(|()| {
            rep.floor = Some(crossed(&here));
            rep
        });
        // The dialer closes once it has read: on a kept connection, its stream.
        match &done {
            Ok(_) if using.is_some() => {
                drop(timeout(Duration::from_secs(5), r.read_to_end(0)).await)
            }
            Ok(_) => drop(timeout(Duration::from_secs(5), conn.closed()).await),
            Err(e) => end(conn, using.is_some(), &mut s, &mut r, gave_up(e)),
        }
        record(store, &id, &done).await;
        return done;
    }
    let led = async {
        if redeemed && hello.leads {
            lead(store, &mut s, &mut r, false).await?;
        }
        exchange(store, &mut s, &mut r, false, &mut rep, ep).await
    };
    let done = match led.await {
        Ok(()) => {
            // The dialer reads last: it closes once it has, or, keeping the
            // connection, ends its stream.
            match hello.keeps {
                true => {
                    let _ = timeout(Duration::from_secs(5), r.read_to_end(0)).await;
                    keep(ep, conn);
                }
                false => drop(timeout(Duration::from_secs(5), conn.closed()).await),
            }
            Ok(rep)
        }
        Err(e) if closed_busy(&e) => {
            let why = format!("{}: {e:#}", rep.label);
            return Err(Failed(Failure::Refused(Why::Busy), why).into());
        }
        // As the dialer does.
        Err(e) if store.gives_way(&e) => {
            end(conn, using.is_some(), &mut s, &mut r, CLOSED_BUSY);
            let why = format!("{} ({})", rep.label, short(&id));
            return Err(e.context(Failed(Failure::Refused(Why::Busy), why)));
        }
        Err(e) => {
            end(conn, using.is_some(), &mut s, &mut r, gave_up(&e));
            Err(lost(rep, e))
        }
    };
    record(store, &id, &done).await;
    done
}

/// A session [`serve`] is serving, or one [`session`] dialed past its
/// handshake (`dialed`), said to its store as it begins and ends.
struct Served<'a, S: Store>(&'a S, String, bool);

impl<'a, S: Store> Served<'a, S> {
    fn new(store: &'a S, peer: &str, dialed: bool) -> Self {
        let served = Served(store, peer.to_string(), dialed);
        served.mark(true);
        served
    }

    fn mark(&self, on: bool) {
        match self.2 {
            true => self.0.carrying(&self.1, on),
            false => self.0.serving(&self.1, on),
        }
    }
}

impl<S: Store> Drop for Served<'_, S> {
    fn drop(&mut self) {
        self.mark(false);
    }
}

/// Whether this copy may redeem `ticket`, and how (`redeem`'s chain and
/// whether it leaves its own), checked before a join is stored, so one that
/// may not is refused before anything is (da-4qpwf).
pub async fn may_redeem(store: &impl Store, ticket: &Ticket) -> Result<(String, Option<String>)> {
    Ok(match store.chain().await? {
        None => (String::new(), None),
        Some((id, _)) if ticket.about.chain.as_ref() == Some(&id) => (id, None),
        Some((id, n)) if store.leave(true).await.is_err() => bail!(
            "this copy is in sync chain {id} ({n} members); a copy belongs to one chain. \
             To join another, `datum sync chain leave` first (every entry is kept), or use \
             a copy that isn't in one"
        ),
        Some((id, _)) => (String::new(), Some(id)),
    })
}

/// The inviting device itself answered that it does not hold the invite (a
/// ticket it never made, or one a restore took back): no member will, so a
/// pending join ends (da-4qpwf). The refusal's kind stays under it.
#[derive(Debug)]
pub struct Disowned;

impl std::fmt::Display for Disowned {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("the inviting device does not hold this invite")
    }
}

impl std::error::Error for Disowned {}

/// Whether a person's join that failed so is kept as the pending join
/// (da-4qpwf): whenever a retry may change it, a member's refusal of the
/// moment among them (one not holding the invite yet, paused), and never
/// for this copy's own failure, which has no kind (its own pause).
pub fn join_kept(ticket: &Ticket, e: &anyhow::Error) -> bool {
    failure(e).is_some() && retries(ticket, e)
}

/// What a member said of a join it did not admit and that is kept
/// ([`join_kept`]), in words; none where no member answered.
pub fn answered(e: &anyhow::Error) -> Option<String> {
    match failure(e)? {
        Failure::Refused(Why::UnknownInvite) => {
            Some("a device in the chain does not hold this invite yet".into())
        }
        Failure::Refused(Why::Paused) => Some("sync is paused on a device in the chain".into()),
        Failure::Refused(Why::Upgrade) => Some(e.to_string()),
        _ => None,
    }
}

/// Whether a redeem of `ticket` that failed so may be tried again later
/// (da-4qpwf): no member reached, or one that does not hold the invite yet,
/// is busy, paused or across a sync floor — until the invite expires. A used
/// or expired invite, a refusal of this copy, is no retry's to change: the
/// pending join says so and stops.
pub fn retries(ticket: &Ticket, e: &anyhow::Error) -> bool {
    if ticket.about.expires.is_some_and(|at| at <= unix_now()) || e.is::<Disowned>() {
        return false;
    }
    match failure(e) {
        None | Some(Failure::Unreachable | Failure::TimedOut) => true,
        Some(Failure::Refused(why)) => {
            matches!(
                why,
                Why::UnknownInvite | Why::Busy | Why::Paused | Why::Upgrade
            )
        }
        Some(_) => false,
    }
}

/// Redeem `ticket`'s invite and sync, with the first of its addresses that
/// admits it. A copy invited back into its own chain — a revoked device —
/// rejoins it, as a new device joins (da-j8c4l). A copy in another chain is
/// refused before anything is sent: its ops would flow one way into the
/// other chain (da-mepav) — unless they are its own alone, when it leaves
/// its chain once admitted (da-h7pnc).
pub async fn redeem(
    store: &impl Store,
    ep: &Endpoint,
    ticket: &Ticket,
    asked: bool,
) -> Result<Report> {
    let (chain, leaves) = may_redeem(store, ticket).await?;
    let invite = Redeem {
        secret: &ticket.secret,
        chain,
        leaves,
    };
    let mut rep = Err(anyhow!("the ticket names no address"));
    // The ticket's maker comes first (`link`).
    let maker = ticket.addrs.first().map(|a| a.id);
    // A member rejoining is named among its chain's members (da-j8c4l).
    for addr in ticket.addrs.iter().filter(|a| a.id != ep.id()) {
        // A person waiting gives each address [`Asked`]'s few seconds: the
        // inviter offline must leave a member the time to answer.
        let reach = asked.then(Asked::now);
        rep = dial(store, ep, addr.clone(), Some(&invite), reach.as_ref()).await;
        if let Err(e) = &rep {
            let from = ticket.about.from.as_deref();
            store.tried(addr, from.filter(|_| Some(addr.id) == maker), e);
        }
        // Unreachable, or a member not yet holding the invite: the next
        // address may admit. Any other refusal stops here, a paused inviter
        // too, and so does another protocol: going on would report whatever
        // the last address said, often «could not reach», in place of the
        // words that say what to do.
        let next = rep.as_ref().err().and_then(failure);
        if next == Some(Failure::Refused(Why::Busy)) {
            store.mark_gave_way().await?;
        }
        // The maker not holding it, no member will: final (da-4qpwf).
        if Some(addr.id) == maker && next == Some(Failure::Refused(Why::UnknownInvite)) {
            return rep.map_err(|e| e.context(Disowned));
        }
        if !matches!(
            next,
            Some(Failure::Unreachable | Failure::Refused(Why::UnknownInvite | Why::Busy))
        ) {
            break;
        }
    }
    // An inviter stops serving its invite once it expires, so a late
    // ticket reaches no one; this clock says why. Only then: a clock that
    // is wrong must not refuse an invite still served (da-l9kdr).
    let late = ticket.about.expires.is_some_and(|at| at <= unix_now());
    // Used, after an attempt gave way to a session served once it had
    // reached a member (da-gvia0, da-vj3ly), in this process or one before a
    // restart (da-6ziyj): that member may have admitted it before the dial
    // closed, so it is a member now. A plain dial says which; refused, the
    // invite's words stand (da-4qpwf), and the caller ends the join. A member
    // busy says nothing of it: the join tries again, as any busy one does
    // (da-fs1xs).
    let used = rep.as_ref().err().and_then(failure) == Some(Failure::Refused(Why::InviteUsed));
    if used && store.marked_gave_way().await? {
        let mut busy = None;
        for addr in ticket.addrs.iter().filter(|a| a.id != ep.id()) {
            let reach = asked.then(Asked::now);
            match dial(store, ep, addr.clone(), None, reach.as_ref()).await {
                Ok(plain) => return Ok(plain),
                Err(e) if failure(&e) == Some(Failure::Refused(Why::Busy)) => {
                    busy = busy.or(Some(e))
                }
                Err(_) => {}
            }
        }
        if let Some(e) = busy {
            return Err(e);
        }
    }
    match rep {
        Err(e) if late && failure(&e) == Some(Failure::Unreachable) => {
            let why = "invite expired: ask the inviting device for a new one";
            Err(e.context(Failed(Failure::Late, why.into())))
        }
        rep => rep,
    }
}

// ─── Login (da-mzqs4) ───────────────────────────────────────────────────────

/// `datum sync login`: one message, from datum.day to the waiting CLI, and
/// one reply. The CLI listens with its device key, to which the page seals
/// the account it signed in to; the bytes are opaque here.
pub const LOGIN: &[u8] = b"datum/login/1";
/// Where datum.day signs a CLI in: the [`Login`] rides in the fragment.
pub const LOGIN_LINK: &str = "https://datum.day/sync/login#";

/// What a login link carries: where the CLI waits, and its one-time nonce.
#[derive(Serialize, Deserialize)]
pub struct Login {
    pub addr: EndpointAddr,
    pub nonce: String,
}

impl Login {
    pub fn link(&self) -> Result<String> {
        Ok(format!(
            "{LOGIN_LINK}{}",
            BASE32_NOPAD.encode(&serde_json::to_vec(self)?)
        ))
    }

    /// A login, or a link holding one.
    pub fn decode(s: &str) -> Result<Self> {
        let s = unwrapped(s);
        let s = s.rsplit('#').next().unwrap_or(&s);
        let bytes = BASE32_NOPAD
            .decode(s.to_uppercase().as_bytes())
            .context("not a datum login link")?;
        serde_json::from_slice(&bytes).context("not a datum login link")
    }
}

/// How long a connection to a login has to send its message.
const LOGIN_READ: Duration = Duration::from_secs(10);

/// The endpoint a login waits on, under the device key `secret`: [`LOGIN`]
/// alone, so it never serves a sync; once it names its relay.
pub async fn bind_login(secret: [u8; 32], net: &Net) -> Result<Endpoint> {
    let ep = bind_for(secret, net, vec![LOGIN.to_vec()]).await?;
    if relayed(net) {
        let _ = timeout(Duration::from_secs(10), ep.online()).await;
    }
    Ok(ep)
}

/// Wait on `ep` until a message `opens` takes: each is answered with what
/// `opens` said of it, so a page sealing to another key or with another
/// nonce is told, and this goes on waiting.
pub async fn login_wait<T>(ep: &Endpoint, opens: impl Fn(&[u8]) -> Result<T>) -> Result<T> {
    loop {
        let incoming = ep.accept().await.context("the endpoint closed")?;
        // One at a time, each given a few seconds to say its message: a
        // connection that says nothing does not hold up the next.
        let read = async {
            let conn = accepted(incoming).await?;
            let (s, mut r) = conn.accept_bi().await?;
            let message = get(&mut r, MAX_HELLO).await?;
            anyhow::Ok((conn, s, message))
        };
        let Ok(Ok((conn, mut s, message))) = timeout(LOGIN_READ, read).await else {
            continue;
        };
        let opened = opens(&message);
        let reply = match &opened {
            Ok(_) => serde_json::json!({"ok": true}),
            Err(e) => serde_json::json!({"error": format!("{e:#}")}),
        };
        // The account is taken whether or not the reply reaches the page.
        if put_json(&mut s, &reply).await.is_ok() && s.finish().is_ok() {
            // The sender closes once it has read the reply.
            let _ = timeout(Duration::from_secs(5), conn.closed()).await;
        }
        if let Ok(t) = opened {
            return Ok(t);
        }
    }
}

/// Send `message` to the login `to` waits on, from `ep`: what it answered,
/// its refusal as the error.
pub async fn login_send(ep: &Endpoint, to: &Login, message: &[u8]) -> Result<()> {
    let conn = connect(ep, to.addr.clone(), LOGIN, dial_limit()).await?;
    let (mut s, mut r) = conn.open_bi().await?;
    put(&mut s, message).await?;
    let reply: serde_json::Value = get_json(&mut r, MAX_HELLO).await?;
    conn.close(0u32.into(), b"done");
    match reply["error"].as_str() {
        Some(e) => bail!("the CLI refused the sign-in: {e}"),
        None => Ok(()),
    }
}

/// An endpoint that only dials, under `secret`: a page's, sending a login.
pub async fn bind_dialer(secret: [u8; 32], net: &Net) -> Result<Endpoint> {
    bind_for(secret, net, Vec::new()).await
}

// ─── The endpoint ───────────────────────────────────────────────────────────

/// How the endpoint reaches its peers.
pub enum Net {
    /// n0's relays and discovery.
    N0,
    /// This one relay (a URL), and nothing else to find peers by.
    Relay(String),
    /// This one address, with no relay and no discovery (a LAN, the tests).
    #[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
    Local(std::net::SocketAddr),
}

/// Whether an endpoint on `net` has relays to reach.
fn relayed(net: &Net) -> bool {
    match net {
        #[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
        Net::Local(_) => false,
        _ => true,
    }
}

/// The endpoint whose key is `secret`, the db's endpoint key.
pub async fn bind(secret: [u8; 32], net: &Net) -> Result<Endpoint> {
    let ep = bind_now(secret, net).await?;
    if relayed(net) {
        // The address a ticket or a peer is handed should name the relay.
        let _ = timeout(Duration::from_secs(10), ep.online()).await;
    }
    Ok(ep)
}

/// [`bind`] with no wait for the relay: a person is waiting ([`Asked`]).
pub async fn bind_now(secret: [u8; 32], net: &Net) -> Result<Endpoint> {
    bind_for(secret, net, vec![ALPN.to_vec(), DIFF.to_vec()]).await
}

/// Whether this is datum.day's build. WebKit (Safari, every iOS browser)
/// refuses a relay's certificate for a host spelled with iroh's trailing dot,
/// `…iroh.link.`, so the browser names every relay without it (da-fbx2s).
/// Native keeps iroh's fully qualified spelling, as iroh advises for DNS.
const BROWSER: bool = cfg!(all(target_family = "wasm", target_os = "unknown"));

/// `url` with no trailing dot on its host: the same relay.
fn undotted(url: &RelayUrl) -> RelayUrl {
    let mut u = (**url).clone();
    match u
        .host_str()
        .and_then(|h| h.strip_suffix('.'))
        .map(str::to_owned)
    {
        Some(host) if u.set_host(Some(&host)).is_ok() => u.into(),
        _ => url.clone(),
    }
}

/// n0's relays, as the browser names them: iroh's default map, undotted.
fn n0_relays() -> Vec<RelayUrl> {
    let map = iroh::defaults::prod::default_relay_map();
    map.urls::<Vec<_>>().iter().map(undotted).collect()
}

/// `addr` with each relay undotted, so the browser reaches a peer that
/// names its relay as iroh spells it (a native copy's) by the relay's
/// other spelling.
fn undotted_addr(addr: EndpointAddr) -> EndpointAddr {
    let addrs = addr.addrs.into_iter().map(|a| match a {
        TransportAddr::Relay(url) => TransportAddr::Relay(undotted(&url)),
        other => other,
    });
    EndpointAddr::from_parts(addr.id, addrs)
}

/// A lookup whose every relay is undotted: a native copy publishes its own as
/// iroh spells it, so a member known by its id alone, as the account record
/// lists them, was never reached from WebKit (da_darmwrph).
#[derive(Debug)]
struct Undotted<T>(T);

impl<T: AddressLookup> AddressLookup for Undotted<T> {
    fn resolve(&self, id: EndpointId) -> Option<BoxStream<Result<Item, LookupError>>> {
        let found = self.0.resolve(id)?.map(|item| {
            item.map(|i| {
                let (from, at) = (i.provenance(), i.last_updated());
                Item::new(undotted_addr(i.into_endpoint_addr()).into(), from, at)
            })
        });
        Some(Box::pin(found))
    }
}

/// n0's resolver, [`Undotted`].
#[derive(Debug)]
struct UndottedN0;

impl AddressLookupBuilder for UndottedN0 {
    fn into_address_lookup(
        self,
        ep: &Endpoint,
    ) -> Result<impl AddressLookup, AddressLookupBuilderError> {
        let n0 = PkarrResolver::n0_dns().into_address_lookup(ep)?;
        Ok(Undotted(n0))
    }
}

/// The endpoint whose key is `secret`, serving `alpns`.
async fn bind_for(secret: [u8; 32], net: &Net, alpns: Vec<Vec<u8>>) -> Result<Endpoint> {
    let builder = match net {
        Net::N0 if BROWSER => Endpoint::builder(presets::N0)
            .relay_mode(RelayMode::custom(n0_relays()))
            .clear_address_lookup()
            .address_lookup(PkarrPublisher::n0_dns())
            .address_lookup(UndottedN0),
        Net::N0 => Endpoint::builder(presets::N0),
        Net::Relay(url) => {
            let url: RelayUrl = url.parse().context("not a relay URL")?;
            let url = if BROWSER { undotted(&url) } else { url };
            Endpoint::builder(presets::Minimal).relay_mode(RelayMode::custom([url]))
        }
        #[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
        Net::Local(addr) => Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::Disabled)
            .clear_ip_transports()
            .bind_addr(*addr)?,
    };
    let ep = builder
        .secret_key(SecretKey::from_bytes(&secret))
        .alpns(alpns)
        .bind()
        .await?;
    keeper(&ep.id().to_string(), |k| {
        k.relayed = relayed(net);
        k.relay_failed.clear();
    });
    // A retry's dial clears the error iroh shows, so a relay failing over and
    // over reads, for a moment each time, as one still connecting (da-y0x4d).
    // Detached: it reads the status as it is now, then each change, and ends
    // with the watch, once the last clone of the endpoint is dropped.
    let (id, mut relays) = (ep.id().to_string(), ep.home_relay_status());
    drop(n0_future::task::spawn(async move {
        let mut now = relays.get();
        loop {
            keeper(&id, |k| {
                for r in &now {
                    let url = r.url().to_string();
                    match (r.is_connected(), r.last_error()) {
                        (true, _) => drop(k.relay_failed.remove(&url)),
                        (false, Some(_)) => drop(k.relay_failed.insert(url)),
                        _ => {}
                    }
                }
            });
            match relays.updated().await {
                Ok(next) => now = next,
                Err(_) => break,
            }
        }
    }));
    Ok(ep)
}

#[cfg(test)]
mod tests;
