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
//!   the side applying sends a [`BUSY`] frame, which a reader skips: a
//!   first sync of 32k ops takes minutes and is not a dead peer. A store
//!   whose apply runs elsewhere ([`Store::yields`], a browser's CLI) is sent
//!   BUSYs while it runs too, and its chunks double (da-89ujs): each is a
//!   process that commits, and a commit rewrites every index page the chunk
//!   touched, however few ops it held. So is the side verifying, whose hash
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
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{anyhow, bail, ensure, Context, Result};
use data_encoding::BASE32_NOPAD;
use futures_util::future::{select, Either};
use iroh::endpoint::{
    presets, Connection, ConnectionError, Incoming, ReadError, ReadExactError, RecvStream,
    SendStream, TransportErrorCode, VarInt, WriteError,
};
pub use iroh::{Endpoint, EndpointAddr};
use iroh::{RelayMode, RelayUrl, SecretKey, TransportAddr, Watcher};
use n0_future::time::{sleep, timeout, Instant};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub mod web;

pub const ALPN: &[u8] = b"datum/sync/2";
/// `datum sync diff`: what two copies hold differently, read-only.
const DIFF: &[u8] = b"datum/sync-diff/1";
const MAX_FRAME: usize = 64 << 20;
const MAX_HELLO: usize = 64 << 10;
/// A chain's records, from a dialer not yet admitted, or in an order to
/// delete a copy.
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
}
/// Per hid, the hash of the entry's row.
pub type Digest = BTreeMap<String, String>;

/// What applying a chunk of ops did.
pub struct Applied {
    pub applied: usize,
    pub conflicts: usize,
    /// Ops refused, each named with the reason.
    pub refused: Vec<String>,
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
    /// applies whole: each op's deps sort before it.
    async fn ops_since(
        &self,
        peer: &str,
        since: &Vector,
        asked: &Runs,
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
    /// member this copy has not itself seen (da-fly3f). `offline`: the
    /// session failed before it reached `peer` (da-ueb4p).
    async fn record_session(
        &self,
        peer: &str,
        vector: Option<&Vector>,
        verify: Option<bool>,
        error: Option<&anyhow::Error>,
        offline: bool,
        met: &[EndpointAddr],
    ) -> Result<()>;
    /// Where this copy last saw the members of its chain, to pass on.
    async fn known(&self) -> Result<Vec<EndpointAddr>>;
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
}

/// A pasted code or link with every whitespace character taken out
/// (da-uss21): none of base32, a link or `datum-agent:` holds one, so a space
/// or a line break is a chat's or a form's wrap, never content.
pub fn unwrapped(s: &str) -> String {
    s.split_whitespace().collect()
}

/// Seconds since the epoch, in a browser too.
pub fn unix_now() -> u64 {
    use n0_future::time::SystemTime;
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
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
/// chain's records alone ([`members`]).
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
    pub got: usize,
    pub conflicts: usize,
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
    /// The chain of one this copy left to redeem the invite, and the chain
    /// it joined (da-h7pnc).
    pub left: Option<(String, String)>,
    /// How the session reached the peer, as `datum sync -v` says it.
    #[serde(skip)]
    pub route: Option<String>,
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
            sent: 0,
            got: 0,
            conflicts: 0,
            verified: None,
            verify: String::new(),
            diffed: false,
            vector: BTreeMap::new(),
            left: None,
            round: 0,
            route: None,
            kept: false,
            waits: false,
            ends: false,
            sums: false,
            asks: false,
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
            "{}: sent {}, got {}, conflicts {}, {}",
            self.label, self.sent, self.got, self.conflicts, self.verify
        )
    }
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

/// Apply `ops` under the store's [`apply_gate`](Store::apply_gate), in
/// chunks, and between chunks send a [`BUSY`]: where the store
/// [`yields`](Store::yields) a [`CHUNK`] first and then twice the last, each
/// run [`busy`], and otherwise a [`FIRST`] and then as many as take
/// [`idle`]`/16`, at most twice the last — never over [`MAX_CHUNK`]. `size`
/// is the session's: a round goes on at the size the last ended at, where
/// each began at its first again, and a big catch-up paid a process a chunk
/// eight times a round (da-dwm2y). Its [`progress`](Store::progress) is the session's too:
/// `before` applied in its earlier rounds, of `of` in all.
async fn apply(
    store: &impl Store,
    s: &mut SendStream,
    ops: &[String],
    rep: &mut Report,
    size: &mut usize,
    (before, of): (usize, usize),
) -> Result<()> {
    if ops.is_empty() {
        return Ok(());
    }
    // Applying from the first chunk, which may be the whole round.
    store.progress(before, of);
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
            false => store.apply(chunk).await?,
            true => busy(s, store.apply(chunk)).await?,
        };
        *size = match store.yields() {
            true => (2 * *size).min(MAX_CHUNK),
            false => pace(*size, took),
        };
        done += chunk.len();
        store.progress(before + done, of);
        for why in &applied.refused {
            eprintln!("refused from {}: {why}", rep.label);
        }
        rep.got += applied.applied;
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
        let chunk = store.sign(since, size).await?;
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

/// Swap ops until neither side's vector moves, then compare state hashes.
async fn exchange(
    store: &impl Store,
    s: &mut SendStream,
    r: &mut RecvStream,
    dialer: bool,
    rep: &mut Report,
) -> Result<()> {
    let size = if store.yields() { CHUNK } else { FIRST };
    let (mut last, mut quiet, mut before, mut size, mut ends) = (None, 0, 0, size, false);
    let mut n = 0;
    while quiet < MAX_ROUNDS {
        // A peer before it is sent no `Ask`: no stub is read for it.
        let mine = match rep.asks {
            true => store.ask().await?,
            false => Ask {
                vector: store.vector().await?,
                ..Ask::default()
            },
        };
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
        if last.as_ref() == Some(&round) {
            break;
        }
        n += 1;
        // Counted as each goes, so a session cut short says what it cost.
        let (id, waits, sent) = (&rep.id, rep.waits, &mut rep.sent);
        let theirs = &round.1;
        let send = async {
            store.preparing(n, 0);
            let ops_since = store.ops_since(id, &theirs.vector, &theirs.provisional, self::round());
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
            let left = match ops.len() >= self::round() {
                true => ops
                    .len()
                    .max(ahead(&store.vector().await?, &theirs.vector) as usize),
                false => ops.len(),
            };
            store.round(n, left);
            for (i, op) in ops.iter().enumerate() {
                put(s, op.as_bytes()).await?;
                *sent += 1;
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
        let full = rep.round > 0 && (ops >= self::round() || lines.len() >= rep.round);
        // A round the peer filled has more behind it, as many as its vector
        // holds past this copy's (da-dwm2y): a big catch-up says how far it
        // is in all, not in this round. Never fewer than the round brought:
        // a peer signing an import's baselines as the rounds go sends ops
        // its vector did not yet hold.
        let more = rep.round > 0 && lines.len() >= rep.round;
        let left = match more {
            true => lines
                .len()
                .max(ahead(&round.1.vector, &round.0.vector) as usize),
            false => lines.len(),
        };
        if more {
            store.more();
        }
        let got = rep.got;
        apply(store, s, &lines, rep, &mut size, (before, before + left)).await?;
        // Test knob: no end (the mutation control).
        let end = env::<u8>("DATUM_SYNC_TEST_END") != Some(0);
        // The peer filled its round, and under half of it was new to this
        // copy (`rep.got` counts what applied, the whole round by now).
        ends = end && rep.ends && more && 2 * (rep.got - got) < lines.len();
        before += lines.len();
        quiet += usize::from(!full);
        last = Some(round);
    }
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
            get_json(r, MAX_RECORDS).await?
        }
        false => {
            let theirs = get_json(r, MAX_RECORDS).await?;
            put_json(s, &store.records().await?).await?;
            theirs
        }
    };
    // Nothing more moves on the wire: the gate is waited out in silence.
    let _gate = store.apply_gate().await?;
    store.hold(&theirs).await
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
    let (vector, verify, error, offline, met) = match rep {
        Ok(r) if floor.is_some() => (None, None, floor.as_ref(), false, &r.met[..]),
        Ok(r) => (Some(&r.vector), r.verified, None, false, &r.met[..]),
        Err(e) => (
            e.downcast_ref::<Lost>().map(|Lost(r, _)| &r.vector),
            None,
            Some(e),
            failure(e) == Some(Failure::Unreachable),
            &[][..],
        ),
    };
    let _ = store
        .record_session(id, vector, verify, error, offline, met)
        .await;
}

/// What a handshake passes on of [`Store::known`]: failing to read it
/// never stops a sync.
async fn known(store: &impl Store) -> Vec<EndpointAddr> {
    let mut known = store.known().await.unwrap_or_default();
    known.truncate(MAX_KNOWN);
    known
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
    let mut hello = Hello {
        label: store.label(),
        addr: ep.addr(),
        invite: invite.map(|r| r.secret.to_string()),
        chain: invite.map(|r| r.chain.clone()),
        holds,
        proves: invite.is_none(),
        typed: true,
        busy: true,
        // Neither a redeemer nor a copy ordered to delete itself is told
        // where the members are (da-in2vl).
        known: match (invite, &order) {
            (None, None) => known(store).await,
            _ => Vec::new(),
        },
        round: round(),
        waits: true,
        ends: true,
        sums: true,
        asks: asks(),
        keeps: true,
        obeys: true,
        wipe: order.clone().unwrap_or_default(),
        crosses: true,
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
            let reply: Reply = get_json(&mut r, MAX_RECORDS).await?;
            Ok::<_, anyhow::Error>((s, r, reply))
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
            get_json(&mut r, MAX_RECORDS).await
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
    let carried;
    let (label, added, met, round, waits, ends, sums, asks, keeps, crossing) = match reply {
        Reply::Welcome {
            label,
            addr,
            known,
            round,
            waits,
            ends,
            sums,
            asks,
            keeps,
            crosses,
            version,
        } => {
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
            // Its own handshake may refuse too (a paused copy): only then
            // does it leave. Given the invite, it marks where this copy was
            // admitted, so a join cut short before any op applies resumes
            // there (da-38eye).
            let admitted = async {
                let added = store
                    .handshake(
                        &id,
                        &label,
                        &addr,
                        invite.map(|r| r.secret),
                        None,
                        0,
                        &version,
                        None,
                        true,
                    )
                    .await?;
                if left.is_some() {
                    store.leave(false).await?;
                }
                Ok::<_, anyhow::Error>(added)
            };
            match admitted.await {
                Ok(added) => (
                    label, added, known, round, waits, ends, sums, asks, keeps, crossing,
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
    let mut rep = Report::new(label, id, added, invite.is_some(), met);
    rep.round = round;
    rep.waits = waits;
    rep.ends = ends;
    rep.sums = sums;
    rep.asks = asks && self::asks();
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
        rep.route = route(&conn);
        rep.kept = kept;
        rep.floor = Some(crossed(&why));
        return Ok(rep);
    }
    let done = exchange(store, &mut s, &mut r, true, &mut rep).await;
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
    rep.route = route(&conn);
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

/// The path a connection sends on: direct to an address, or relayed.
fn route(conn: &Connection) -> Option<String> {
    let paths = conn.paths();
    let path = paths.iter().find(|p| p.is_selected())?;
    Some(match path.remote_addr() {
        TransportAddr::Ip(a) => format!("direct {a}"),
        TransportAddr::Relay(url) => format!("relayed via {url}"),
        other => other.to_string(),
    })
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
/// invite.
pub async fn serve(store: &impl Store, ep: &Endpoint, arriving: Arriving) -> Result<Report> {
    let (conn, kept) = match arriving {
        Arriving::Dialed(incoming) => (accepted(*incoming).await?, None),
        Arriving::Kept(using, s, r) => (using.conn.clone(), Some((using, s, r))),
    };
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
    let hello: Hello = get_json(&mut r, MAX_RECORDS).await?;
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
            false => store
                .handshake(
                    &id,
                    &hello.label,
                    &hello.addr,
                    hello.invite.as_deref().filter(|_| !diff),
                    hello.chain.as_deref(),
                    hello.holds,
                    &hello.version,
                    records.as_deref(),
                    false,
                )
                .await
                .map_err(|e| (e.downcast_ref::<Refusal>().map_or(Why::Other, |r| r.0), e)),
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
    let welcome = Reply::Welcome {
        label: store.label(),
        addr: ep.addr(),
        known: self::known(store).await,
        round: round(),
        waits: true,
        ends: true,
        sums: true,
        asks: asks(),
        keeps: true,
        crosses: !before,
        version: store.version(),
    };
    put_json(&mut s, &welcome).await?;
    let redeemed = hello.invite.is_some() && !diff;
    let mut rep = Report::new(hello.label, id.clone(), !known, redeemed, hello.known);
    rep.round = hello.round;
    rep.waits = hello.waits;
    rep.ends = hello.ends;
    rep.sums = hello.sums;
    rep.asks = hello.asks && asks();
    rep.kept = using.is_some();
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
    let done = match exchange(store, &mut s, &mut r, false, &mut rep).await {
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

/// The endpoint whose key is `secret`, serving `alpns`.
async fn bind_for(secret: [u8; 32], net: &Net, alpns: Vec<Vec<u8>>) -> Result<Endpoint> {
    let builder = match net {
        Net::N0 if BROWSER => {
            Endpoint::builder(presets::N0).relay_mode(RelayMode::custom(n0_relays()))
        }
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
mod tests {
    use super::*;
    use serde_json::{json, Value};

    /// Whether this version reads a frame the previous one wrote, and writes
    /// it back with every field that one reads.
    type Reads = fn(&Value) -> Result<(), String>;

    fn reads<T: Serialize + DeserializeOwned>(old: &Value) -> Result<(), String> {
        let t: T = serde_json::from_value(old.clone()).map_err(|e| format!("unread: {e}"))?;
        let new = serde_json::to_value(t).map_err(|e| e.to_string())?;
        match lacks(&new, old, "", true) {
            None => Ok(()),
            Some(at) => Err(format!(
                "written back without {at} as the previous version has it"
            )),
        }
    }

    /// Where `new` lacks something of `old`: a key or an element, or with
    /// `values` a value it holds.
    fn lacks(new: &Value, old: &Value, at: &str, values: bool) -> Option<String> {
        match (new, old) {
            (Value::Object(n), Value::Object(o)) => o.iter().find_map(|(k, v)| {
                let at = format!("{at}/{k}");
                n.get(k)
                    .map_or(Some(at.clone()), |n| lacks(n, v, &at, values))
            }),
            (Value::Array(n), Value::Array(o)) if !values || n.len() == o.len() => {
                o.iter().enumerate().find_map(|(i, o)| {
                    let at = format!("{at}/{i}");
                    n.get(i)
                        .map_or(Some(at.clone()), |n| lacks(n, o, &at, values))
                })
            }
            _ => (values && new != old).then(|| format!("{at} = {old}")),
        }
    }

    fn kind<T: Serialize + DeserializeOwned>(
        name: &'static str,
        t: T,
    ) -> (&'static str, Value, Reads) {
        (name, serde_json::to_value(t).unwrap(), reads::<T>)
    }

    /// One frame of each kind, as this version writes it, every field set.
    fn kinds() -> Vec<(&'static str, Value, Reads)> {
        let addr = EndpointAddr::new(SecretKey::from_bytes(&[1; 32]).public())
            .with_relay_url("https://relay.example/".parse().unwrap())
            .with_ip_addr("192.0.2.1:4433".parse().unwrap());
        let version = Version {
            datum: "3.0.0-beta (440b271)".into(),
            schema: 57,
            floor: Some(56),
        };
        let line = r#"{"op":"set","endpoint":"e","seq":1}"#.to_string();
        let vector: Vector = [("e".to_string(), 1)].into();
        let digest: Digest = [("h".to_string(), "ab12".to_string())].into();
        vec![
            kind(
                "hello",
                Hello {
                    label: "laptop".into(),
                    addr: addr.clone(),
                    invite: Some("secret".into()),
                    chain: Some("chain".into()),
                    holds: 3,
                    proves: true,
                    typed: true,
                    busy: true,
                    known: vec![addr.clone()],
                    round: ROUND,
                    waits: true,
                    ends: true,
                    sums: true,
                    asks: true,
                    keeps: true,
                    obeys: true,
                    wipe: vec![line.clone()],
                    crosses: true,
                    version: version.clone(),
                },
            ),
            kind(
                "welcome",
                Reply::Welcome {
                    label: "phone".into(),
                    addr: addr.clone(),
                    known: vec![addr.clone()],
                    round: ROUND,
                    waits: true,
                    ends: true,
                    sums: true,
                    asks: true,
                    keeps: true,
                    crosses: true,
                    version,
                },
            ),
            kind("refused", Reply::Refused("unknown invite".into())),
            kind(
                "refusal",
                Reply::Refusal {
                    why: "invite already used".into(),
                    kind: Why::InviteUsed,
                },
            ),
            kind("prove", Reply::Prove),
            kind("wipe", Reply::Wipe(vec![line.clone()])),
            kind(
                "why",
                [
                    Why::UnknownInvite,
                    Why::InviteUsed,
                    Why::InviteExpired,
                    Why::Paused,
                    Why::NotMember,
                    Why::Busy,
                    Why::Wiped,
                    Why::Upgrade,
                    Why::Other,
                ],
            ),
            kind("records", vec![line]),
            kind("vector", vector.clone()),
            kind(
                "ask",
                Ask {
                    vector,
                    provisional: [("e".to_string(), vec![[2, 3]])].into(),
                },
            ),
            kind("hash", "ab12".to_string()),
            kind("digest", Some(digest)),
            kind("hids", vec!["h".to_string()]),
            kind(
                "ticket",
                Ticket {
                    addrs: vec![addr],
                    secret: "secret".into(),
                    about: About {
                        from: Some("laptop".into()),
                        chain: Some("chain".into()),
                        expires: Some(1_700_000_000),
                        db: Some("home".into()),
                        role: Some("reader".into()),
                        fields: Some(vec!["coffee".into()]),
                        agent: None,
                    },
                },
            ),
        ]
    }

    const FRAMES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/frames.json");

    fn recorded(now: &[(&'static str, Value, Reads)]) -> BTreeMap<String, Value> {
        now.iter()
            .map(|(k, v, _)| (k.to_string(), v.clone()))
            .collect()
    }

    /// What the recorded frames `old` say of this version's `now`: a kind it
    /// no longer reads or writes back, or else a kind or a key path it writes
    /// that `old` lacks, which a later release could drop unseen (da-igio7).
    fn drift(old: &BTreeMap<String, Value>, now: &[(&str, Value, Reads)]) -> Result<(), String> {
        let broken: Vec<String> = old
            .iter()
            .filter_map(|(name, frame)| match now.iter().find(|k| k.0 == name) {
                None => Some(format!("{name}: no longer written")),
                Some((_, _, reads)) => reads(frame).err().map(|e| format!("{name}: {e}")),
            })
            .collect();
        if !broken.is_empty() {
            return Err(format!(
                "a frame is no longer additive, so a copy one version apart cannot sync with \
                 this one; make it additive, or bump ALPN on purpose and record the frames \
                 again (the crate doc, «Versions»):\n{}",
                broken.join("\n")
            ));
        }
        let gained: Vec<String> = now
            .iter()
            .filter_map(|(name, frame, _)| match old.get(*name) {
                None => Some(format!("{name}: a new kind")),
                Some(was) => lacks(was, frame, "", false).map(|at| format!("{name}: {at}")),
            })
            .collect();
        if !gained.is_empty() {
            return Err(format!(
                "a frame gained a field: record the frames again \
                 (DATUM_SYNC_RECORD_FRAMES=1; the diff only adds):\n{}",
                gained.join("\n")
            ));
        }
        Ok(())
    }

    /// A copy one version apart reads every frame this one writes, and this
    /// one every frame it writes (da-2bnr6): the previous version's frames,
    /// kept in `tests/frames.json`, read here, and come back with every field
    /// they had. A kind there that this version no longer writes fails too,
    /// and so does a kind or a field it writes that the file lacks.
    #[test]
    fn frames_of_the_previous_version_read_both_ways() {
        let now = kinds();
        if std::env::var_os("DATUM_SYNC_RECORD_FRAMES").is_some() {
            let text = serde_json::to_string_pretty(&recorded(&now)).unwrap();
            std::fs::write(FRAMES, text + "\n").unwrap();
            return;
        }
        let old = serde_json::from_str(&std::fs::read_to_string(FRAMES).unwrap()).unwrap();
        if let Err(e) = drift(&old, &now) {
            panic!("{e}");
        }
    }

    /// A field this version writes and the recorded frames lack fails until
    /// they are recorded again, and recording them only adds (da-igio7).
    #[test]
    fn a_field_the_frames_lack_fails_until_recorded() {
        #[derive(Serialize, Deserialize)]
        struct Gained {
            #[serde(flatten)]
            hello: Hello,
            #[serde(default)]
            gained: bool,
        }
        let old = serde_json::from_str(&std::fs::read_to_string(FRAMES).unwrap()).unwrap();
        let mut now = kinds();
        let at = now.iter().position(|k| k.0 == "hello").unwrap();
        let hello = serde_json::from_value(now[at].1.clone()).unwrap();
        now[at] = kind(
            "hello",
            Gained {
                hello,
                gained: true,
            },
        );
        let e = drift(&old, &now).unwrap_err();
        assert!(
            e.contains("a frame gained a field") && e.contains("hello: /gained"),
            "{e}"
        );
        let again = recorded(&now);
        for (name, was) in &old {
            assert_eq!(lacks(&again[name], was, "", true), None, "{name}");
        }
        drift(&again, &now).unwrap();
    }

    /// A link a paste wrapped, a line break or a space anywhere in it, reads
    /// as the link (da-uss21).
    #[test]
    fn a_wrapped_link_reads_as_the_link() {
        let about = About {
            from: Some("laptop".into()),
            ..Default::default()
        };
        let link = Ticket {
            addrs: vec![],
            secret: "s".into(),
            about,
        }
        .link()
        .unwrap();
        for at in [8, JOIN.len() + 5, link.len() - 3] {
            let wrapped = format!(" {}\n {}\t", &link[..at], &link[at..]);
            let t = Ticket::decode(&wrapped).unwrap();
            assert_eq!(t.about.from.as_deref(), Some("laptop"), "{wrapped:?}");
        }
    }

    /// A ticket says its database and whom it admits, and a ticket made
    /// before it said them decodes with neither (da-wm9wb).
    #[test]
    fn a_ticket_says_its_database_and_role_and_an_old_one_neither() {
        let old = BASE32_NOPAD
            .encode(br#"{"addrs":[],"secret":"s","from":"laptop","chain":"c","expires":1}"#);
        let t = Ticket::decode(&format!("{JOIN}{old}")).unwrap();
        assert_eq!(t.about.from.as_deref(), Some("laptop"));
        assert_eq!(
            (t.about.db, t.about.role, t.about.fields),
            (None, None, None)
        );
        let about = About {
            db: Some("home".into()),
            role: Some("reader".into()),
            fields: Some(vec!["coffee".into(), "tea".into()]),
            ..Default::default()
        };
        let link = Ticket {
            addrs: vec![],
            secret: "s".into(),
            about,
        }
        .link()
        .unwrap();
        let t = Ticket::decode(&link).unwrap();
        assert_eq!(t.about.db.as_deref(), Some("home"));
        assert_eq!(t.about.role.as_deref(), Some("reader"));
        assert_eq!(t.about.fields, Some(vec!["coffee".into(), "tea".into()]));
        // Absent, none is written: a member's ticket of before reads the same.
        let bare = Ticket {
            addrs: vec![],
            secret: "s".into(),
            about: About::default(),
        };
        assert_eq!(
            serde_json::to_string(&bare).unwrap(),
            r#"{"addrs":[],"secret":"s"}"#
        );
    }

    /// Two copies that speak different ALPNs are told so in a sentence, on
    /// the side that dials and the side that answers (da-2bnr6).
    #[cfg(not(target_family = "wasm"))]
    #[tokio::test]
    async fn another_protocol_is_said_in_words() {
        let net = Net::Local("127.0.0.1:0".parse().unwrap());
        let this = bind([1; 32], &net).await.unwrap();
        let other = Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::Disabled)
            .clear_ip_transports()
            .bind_addr("127.0.0.1:0".parse::<std::net::SocketAddr>().unwrap())
            .unwrap()
            .secret_key(SecretKey::from_bytes(&[2; 32]))
            .alpns(vec![b"datum/sync/3".to_vec()])
            .bind()
            .await
            .unwrap();
        let answering = async { accepted(other.accept().await.unwrap()).await };
        let (dialed, answered) =
            tokio::join!(connect(&this, other.addr(), ALPN, dial_limit()), answering);
        let e = dialed.err().unwrap();
        assert_eq!(failure(&e), Some(Failure::Protocol));
        let id = other.id().to_string();
        assert_eq!(format!("{e:#}"), format!("{}: {OTHER}", short(&id)));
        let e = answered.err().unwrap();
        assert_eq!(
            format!("{e:#}"),
            format!("a copy dialed this one, and {OTHER}")
        );
    }

    /// A login answers every message, refusing what its check refuses, and
    /// waits on until one is taken (da-mzqs4); its link reads back.
    #[cfg(not(target_family = "wasm"))]
    #[tokio::test]
    async fn a_login_refuses_until_one_message_is_taken() {
        let net = Net::Local("127.0.0.1:0".parse().unwrap());
        let cli = bind_login([3; 32], &net).await.unwrap();
        let page = bind_dialer([4; 32], &net).await.unwrap();
        let to = Login {
            addr: cli.addr(),
            nonce: "n1".into(),
        };
        let to = Login::decode(&to.link().unwrap()).unwrap();
        assert_eq!(to.nonce, "n1");
        let waiting = login_wait(&cli, |m| match m {
            b"right" => Ok(m.to_vec()),
            _ => bail!("not for this login"),
        });
        let sending = async {
            let e = login_send(&page, &to, b"wrong").await.unwrap_err();
            assert_eq!(
                format!("{e:#}"),
                "the CLI refused the sign-in: not for this login"
            );
            login_send(&page, &to, b"right").await
        };
        let (taken, sent) = tokio::join!(waiting, sending);
        sent.unwrap();
        assert_eq!(taken.unwrap(), b"right");
    }

    /// A copy one version apart keeps reading a refusal (da-b6xh6): the
    /// frames below are what a copy before it sends and reads.
    #[test]
    fn a_refusal_reads_across_one_version() {
        let addr = EndpointAddr::new(SecretKey::from_bytes(&[1; 32]).public());
        // An older dialer says nothing of `typed`, and is refused in words.
        let old: Hello = serde_json::from_value(json!({
            "label": "old", "addr": addr, "invite": "s", "chain": "", "holds": 0
        }))
        .unwrap();
        let reply = Reply::refusal(&old, Why::InviteUsed, "invite already used".into());
        assert_eq!(
            serde_json::to_value(&reply).unwrap(),
            json!({"Refused": "invite already used"})
        );
        // A dialer that says so is refused with the kind.
        let typed = Hello { typed: true, ..old };
        let reply = Reply::refusal(&typed, Why::InviteUsed, "invite already used".into());
        assert_eq!(
            serde_json::to_value(&reply).unwrap(),
            json!({"Refusal": {"why": "invite already used", "kind": "invite-used"}})
        );
        // One that says nothing of `proves`, a copy before da-2u95o, is
        // never asked for its records and reads no kind it does not know.
        assert!(!typed.proves);
        let said = |hello: &Hello| {
            serde_json::to_value(Reply::refusal(hello, Why::NotMember, "no".into())).unwrap()
        };
        assert_eq!(said(&typed)["Refusal"]["kind"], "other");
        let proves = Hello {
            proves: true,
            ..typed
        };
        assert_eq!(said(&proves)["Refusal"]["kind"], "not-member");
        // Nor one that says nothing of `busy`, a copy before da-h31wt.
        let said = |hello: &Hello| {
            serde_json::to_value(Reply::refusal(hello, Why::Busy, "busy".into())).unwrap()
        };
        assert_eq!(said(&proves)["Refusal"]["kind"], "other");
        let busy = Hello {
            busy: true,
            ..proves
        };
        assert_eq!(said(&busy)["Refusal"]["kind"], "busy");
        // Nor one that says nothing of a floor, a copy before da-ryhmi.
        let said = |hello: &Hello| {
            serde_json::to_value(Reply::refusal(hello, Why::Upgrade, "update".into())).unwrap()
        };
        assert_eq!(said(&busy)["Refusal"]["kind"], "other");
        let floors = Hello {
            version: Version {
                floor: Some(0),
                ..Version::default()
            },
            ..busy
        };
        assert_eq!(said(&floors)["Refusal"]["kind"], "upgrade");
        // An older acceptor's refusal reads, and «unknown invite» still
        // sends a redeemer on to the next address.
        for (words, kind) in [
            ("unknown invite", Why::UnknownInvite),
            ("Error: unknown invite", Why::UnknownInvite),
            ("invite already used", Why::Other),
        ] {
            let Reply::Refused(why) = serde_json::from_value(json!({ "Refused": words })).unwrap()
            else {
                panic!("{words}: not a refusal");
            };
            let e = refused(why, None);
            assert_eq!(failure(&e), Some(Failure::Refused(kind)), "{words}");
            assert_eq!(e.to_string(), format!("refused: {words}"));
        }
    }

    /// A copy before da-3zqyv says nothing of what it runs, and its Hello
    /// and Welcome still read; a newer copy says both beside the old fields.
    #[test]
    fn a_handshake_without_a_version_reads() {
        let addr = EndpointAddr::new(SecretKey::from_bytes(&[1; 32]).public());
        let old: Hello = serde_json::from_value(json!({
            "label": "old", "addr": addr, "invite": null, "chain": null, "holds": 0, "typed": true
        }))
        .unwrap();
        assert_eq!(old.version, Version::default());
        let welcome = json!({"Welcome": {"label": "old", "addr": addr}});
        let Reply::Welcome { version, .. } = serde_json::from_value(welcome).unwrap() else {
            panic!("not a welcome");
        };
        assert_eq!(version, Version::default());
        let new = Hello {
            version: Version {
                datum: "3.0.900-beta (abc1234)".into(),
                schema: 57,
                floor: None,
            },
            ..old
        };
        let said = serde_json::to_value(&new).unwrap();
        assert_eq!(said["datum"], "3.0.900-beta (abc1234)");
        assert_eq!(said["schema"], 57);
        assert_eq!(said["label"], "old");
    }

    /// A copy below the other's sync floor is told to update, from either
    /// side, and one at the floor or past it is not (da-ryhmi).
    #[test]
    fn a_copy_below_a_floor_is_told_to_update() {
        let v = |schema, floor| Version {
            datum: String::new(),
            schema,
            floor,
        };
        let upgrade = format!(
            "update datum to sync with new: it needs schema 80, this copy runs 79. {NO_RISK}"
        );
        let behind = format!(
            "old runs schema 79, below this copy's sync floor 80: it must update datum to sync. {NO_RISK}"
        );
        let (old, new) = ((&v(79, Some(70)), "old"), (&v(80, Some(80)), "new"));
        assert_eq!(
            below_floor(old, new),
            Some((upgrade.clone(), behind.clone()))
        );
        assert_eq!(
            below_floor(new, old),
            Some((behind.clone(), upgrade.clone()))
        );
        // The copy that must update is told the datum the other runs (da-esct2).
        let named = Version {
            datum: "3.5.2712 (abc1234)".into(),
            ..v(80, Some(80))
        };
        let told = format!(
            "update datum to sync with new: it needs schema 80, this copy runs 79 (new runs \
             datum 3.5.2712). {NO_RISK}"
        );
        assert_eq!(
            below_floor(old, (&named, "new")).map(|w| w.0),
            Some(told.clone())
        );
        assert_eq!(below_floor((&named, "new"), old).map(|w| w.1), Some(told));
        for at in [v(80, Some(70)), v(81, None)] {
            assert_eq!(below_floor((&at, "at"), new), None);
            assert_eq!(below_floor(new, (&at, "at")), None);
        }
        // The refusal reads in its words alone: they name the other copy.
        let e = refused(upgrade.clone(), Some(Why::Upgrade));
        assert_eq!(e.to_string(), upgrade);
        // A copy before da-95avu says nothing of the risk, and it is added.
        let e = refused("old runs schema 79".into(), Some(Why::Upgrade));
        assert_eq!(e.to_string(), format!("old runs schema 79. {NO_RISK}"));
    }

    /// A verify between copies that hold different ops is no verdict, and
    /// names each one ahead (da-t3ey2); over the same ops it is one.
    #[test]
    fn a_verify_is_a_mismatch_only_over_the_same_ops() {
        let v = |seqs: &[(&str, i64)]| -> Vector {
            seqs.iter().map(|(e, s)| (e.to_string(), *s)).collect()
        };
        let (mine, theirs) = (v(&[("a", 3), ("b", 1)]), v(&[("b", 2), ("c", 0)]));
        assert_eq!(
            verdict("B", false, &mine, &theirs, None),
            (
                None,
                "not verified: this copy is 3 changes ahead of B, \
                 B is 1 change ahead of this copy"
                    .into()
            )
        );
        assert_eq!(
            verdict("B", false, &mine, &mine, None),
            (Some(false), "verify MISMATCH".into())
        );
        assert_eq!(
            verdict("B", true, &mine, &theirs, None),
            (Some(true), "verify ok".into())
        );
        // A copy that changed under the verify: hashes that differ are no
        // verdict either (da-o2arv), and ones that agree still are.
        assert_eq!(
            verdict("B", false, &mine, &mine, Some("B")),
            (None, "not verified: B changed as it verified".into())
        );
        assert_eq!(
            verdict("B", true, &mine, &mine, Some("this copy")),
            (Some(true), "verify ok".into())
        );
    }

    /// A dial gave way to a session between the two copies whether it
    /// closed itself or the peer refused it, by the words the peer sends;
    /// a refusal as busy applying is no such dial (da-mghh3).
    #[test]
    fn a_dial_gave_way_closed_or_refused_and_not_when_busy_applying() {
        assert!(gave_way(&closed_carried("phone")));
        let sent = |why: &str| format!("{:#}", anyhow!(why.to_string()));
        assert!(gave_way(&refused(sent(CARRIED_WHY), Some(Why::Busy))));
        assert!(!gave_way(&refused(sent(BUSY_WHY), Some(Why::Busy))));
        let busy = Failure::Refused(Why::Busy);
        let by_this = anyhow!(BUSY_WHY).context(Failed(busy, "refused x".into()));
        assert!(refused_applying(&by_this));
        assert!(!refused_applying(&Failed(busy, "x: closed".into()).into()));
        assert!(!gave_way(&refused(sent(CARRIED_WHY), Some(Why::Other))));
    }

    /// A session waits 60 s on a silent peer, and only a test says less:
    /// the environment natively, [`IDLE_S`] in datum.day (da-eqjri).
    #[test]
    fn idle_is_a_minute_unless_a_test_says() {
        assert_eq!(env::<u64>("DATUM_SYNC_TIMEOUT_S"), None, "set for this run");
        assert_eq!(idle(), Duration::from_secs(60));
        assert_eq!(idle_of(0), Duration::from_secs(60));
        assert_eq!(idle_of(4), Duration::from_secs(4));
    }

    /// A dial waits as long as a session unless a test says less, and
    /// saying it leaves the session's limit alone (da-c6v27).
    #[test]
    fn a_dial_waits_as_long_as_a_session_unless_a_test_says() {
        assert_eq!(
            env::<u64>("DATUM_SYNC_DIAL_TIMEOUT_S"),
            None,
            "set for this run"
        );
        assert_eq!(dial_limit(), idle());
        assert_eq!(dial_limit_of(None), idle());
        assert_eq!(dial_limit_of(Some(0)), idle());
        assert_eq!(dial_limit_of(Some(3)), Duration::from_secs(3));
        assert_eq!(idle(), Duration::from_secs(60));
    }

    /// A dial a person waits on is short, a test's limit still says.
    #[test]
    fn an_asked_dial_is_short_unless_a_test_says() {
        assert_eq!(asked_limit_of(None), ASKED);
        assert_eq!(asked_limit_of(Some(0)), ASKED);
        assert_eq!(asked_limit_of(Some(1)), Duration::from_secs(1));
        assert_eq!(asked_limit_of(Some(9)), Duration::from_secs(9));
        assert!(ASKED < idle());
    }

    /// datum.day's endpoint names n0's relays with no trailing dot, which
    /// WebKit refuses a certificate for, and dials a peer's dotted relay by
    /// the same spelling (da-fbx2s).
    #[test]
    fn the_browser_names_n0_relays_without_the_dot() {
        let dotted = iroh::defaults::prod::default_relay_map().urls::<Vec<RelayUrl>>();
        assert!(dotted.iter().all(|u| u.host_str().unwrap().ends_with('.')));
        let relays = n0_relays();
        let hosts: Vec<_> = relays.iter().map(|u| u.host_str().unwrap()).collect();
        assert_eq!(hosts.len(), dotted.len(), "{hosts:?}");
        assert!(hosts.iter().all(|h| !h.ends_with('.')), "{hosts:?}");
        assert!(hosts.contains(&"euc1-1.relay.n0.iroh.link"), "{hosts:?}");

        let euc: RelayUrl = "https://euc1-1.relay.n0.iroh.link./".parse().unwrap();
        let addr = EndpointAddr::new(SecretKey::from_bytes(&[1; 32]).public())
            .with_relay_url(euc)
            .with_ip_addr("192.0.2.1:4433".parse().unwrap());
        let addr = undotted_addr(addr);
        let relays: Vec<_> = addr.relay_urls().map(|u| u.to_string()).collect();
        assert_eq!(relays, ["https://euc1-1.relay.n0.iroh.link/"]);
        assert_eq!(addr.ip_addrs().count(), 1);
        let plain: RelayUrl = "https://relay.example:3340/".parse().unwrap();
        assert_eq!(undotted(&plain), plain);
        let pathy: RelayUrl = "https://relay.example.:3340/relay.example./x"
            .parse()
            .unwrap();
        let want = "https://relay.example:3340/relay.example./x";
        assert_eq!(undotted(&pathy).to_string(), want);
    }
}
