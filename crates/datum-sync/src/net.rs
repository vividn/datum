//! Easy Sync over iroh, natively (da-rugg8): `datum-sync-wire`'s session
//! over a [`Store`] on `Db`, and what only a native copy does — serve an
//! invite, `sync run`'s daemon, the QR, the host's name. The protocol, the
//! endpoint and the pairing rules are the wire crate's and datum-core's, so
//! datum.day's copy runs the same ones (da-6kpj5).
//!
//! - **Net.** n0's relays and discovery; `DATUM_SYNC_RELAY=<url>` one relay
//!   and nothing else (a private relay, the tests' local one);
//!   `DATUM_SYNC_BIND=<ip:port>` that one address with no relay and no
//!   discovery (a LAN, the tests); both, that relay bound at that address.
//! - **Peers.** A peer is a member of this copy's sync chain (da-odwc7,
//!   da-6177s), and `sync_peers` only remembers where members were last
//!   seen: any member admits the redeemer of the chain's invite, and only
//!   unrevoked members are served or dialed (`Db::sync_handshake`). Anyone
//!   else is refused at the handshake, and so is this copy's own key.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{anyhow, bail, ensure, Context, Result};
use datum_core::db::peers::Peer;
use datum_core::db::{chain, Db, PendingJoin};
use datum_core::error::{DatumError, Refusal as CoreRefusal};
use datum_parse::time::{system_timestamp, TimestampExt};
use datum_sync_wire::{
    accept, answered, dial, failure, gave_way, join_kept, may_redeem, redeem, refused_applying,
    retries, serve, unix_now, About, Applied, Ask, Asked, Diffed, Digest, Endpoint, EndpointAddr,
    Failure, Lost, Net, Refusal, Report, Runs, Store, Ticket, Vector, Version, Why,
};
use futures_util::stream::{FuturesUnordered, StreamExt};
use iroh::{SecretKey, Watcher};
use tokio::time::Instant;

fn now() -> String {
    system_timestamp().to_rfc3339_secs()
}

fn short(id: &str) -> &str {
    &id[..id.len().min(10)]
}

/// The host this copy runs on, which its label is assembled from (da-xijlw).
pub fn host() -> String {
    let mut buf = [0u8; 256];
    // SAFETY: gethostname writes at most `buf.len()` bytes into `buf`.
    if unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) } != 0 {
        return "unknown".into();
    }
    let n = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

/// The user it runs as: `USER`, else `LOGNAME`.
pub fn user() -> Option<String> {
    let user = std::env::var("USER").or_else(|_| std::env::var("LOGNAME"));
    user.ok().filter(|u| !u.is_empty())
}

/// The user a describe names: `username`, the person's own (da-xza37), else
/// the one it runs as.
fn named_user(username: Option<&str>) -> Option<String> {
    username.map(String::from).or_else(user)
}

/// How this copy names itself before it describes itself (da-ey3hz):
/// `<user>@<host>`, so two accounts on one host differ.
pub fn label(username: Option<&str>) -> String {
    chain::assembled(named_user(username).as_deref(), &host(), None)
}

/// What a chain of this copy alone names it, in no chain yet (da-l341o).
pub fn label_alone(db: &Db, username: Option<&str>) -> String {
    db.sync_label_alone(named_user(username).as_deref(), &host())
}

/// Write this copy's `describe` (da-xijlw): `label`, or with none one
/// assembled from its user (`username`, else the one it runs as), host and
/// database's name.
pub fn describe_self(
    db: &Db,
    label: Option<&str>,
    kind: &str,
    username: Option<&str>,
) -> Result<()> {
    Ok(db.sync_describe_self(label, kind, named_user(username).as_deref(), &host())?)
}

/// A copy applying another session's ops refused this one.
const BUSY: Failure = Failure::Refused(Why::Busy);

fn env<T: std::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok()?.parse().ok()
}

/// The session runs on the calling thread, and blocks it while it applies;
/// iroh's own tasks run on a worker, so frames still go out meanwhile, and so
/// does what says how far the session is ([`telling`]).
fn runtime() -> Result<tokio::runtime::Runtime> {
    Ok(tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?)
}

// ─── The store ──────────────────────────────────────────────────────────────

/// A session's store: this copy's `Db`, on the session's own thread, where
/// a command that says how its one session goes hears of it, what to do
/// the first time a peer this copy dialed welcomes it, and the label a
/// `join --label` introduces it by, with the username a join names.
struct DbStore<'a>(
    &'a Db,
    Option<&'a Mutex<Told>>,
    Cell<Option<&'a dyn Fn()>>,
    (Option<&'a str>, Option<&'a str>),
    /// The sessions served now (da-ymgiv), and those it dialed past their
    /// handshake (da-mghh3), one count for every store of a `sync run`.
    Rc<RefCell<(Open, Open)>>,
);

impl<'a> DbStore<'a> {
    fn new(db: &'a Db) -> Self {
        DbStore(db, None, Cell::new(None), (None, None), Default::default())
    }

    fn tell(&self, f: impl FnOnce(&mut Told)) {
        if let Some(told) = self.1 {
            f(&mut told.lock().unwrap());
        }
    }

    /// [`tell`](Self::tell), a step `sync -v` says as it comes.
    fn step(&self, f: impl FnOnce(&mut Told)) {
        self.tell(|t| {
            f(t);
            if t.steps.is_some() {
                t.say_now();
            }
        });
    }
}

/// Per peer, how many sessions with it are open (da-ymgiv): a peer is held
/// until the last of them ends, however many began.
#[derive(Default)]
struct Open(BTreeMap<String, usize>);

impl Open {
    fn open(&mut self, peer: &str) {
        *self.0.entry(peer.to_string()).or_default() += 1;
    }

    fn close(&mut self, peer: &str) {
        if let Some(n) = self.0.get_mut(peer) {
            *n -= 1;
            if *n == 0 {
                self.0.remove(peer);
            }
        }
    }

    fn has(&self, peer: &str) -> bool {
        self.0.contains_key(peer)
    }
}

/// How often a session says what it is doing.
const WAITING: Duration = Duration::from_secs(5);

/// What `connect` and `offer` say of their session as it goes (da-nyg6u):
/// whom it is with, and how far its ops are.
struct Told {
    began: Instant,
    said: Instant,
    /// «still waiting for X», and from the handshake «syncing X»; empty
    /// says nothing.
    whom: String,
    /// Ops sent and of how many, ops received, ops applied and of how many.
    sent: (usize, usize),
    /// The round sending, the ops sent in those before it, and about how
    /// many it sends in all (da-ija0z): a round's alone read as the whole.
    round: (usize, usize, usize),
    got: usize,
    applied: (usize, usize),
    /// The round reading what it sends, and the baselines it signed so far,
    /// until it sends (da-la01w).
    preparing: Option<(usize, usize)>,
    /// A round received was full: the ops applied are one of several
    /// rounds', and their line names which (da-y8yde).
    more: bool,
    /// Every op is applied, and the two copies hash what they hold.
    verifying: bool,
    /// `sync -v`'s (da_3rhgjr9b): each step is said as it comes, to this.
    steps: Option<Box<dyn Fn(String) + Send>>,
}

impl Told {
    fn new(whom: String) -> Arc<Mutex<Self>> {
        let now = Instant::now();
        Arc::new(Mutex::new(Told {
            began: now,
            said: now,
            whom,
            sent: (0, 0),
            round: (0, 0, 0),
            got: 0,
            applied: (0, 0),
            preparing: None,
            more: false,
            verifying: false,
            steps: None,
        }))
    }

    /// `sync -v`'s, of its session with `p`.
    fn steps(p: &Peer, say: impl Fn(String) + Send + 'static) -> Arc<Mutex<Self>> {
        let told = Told::new(format!("still waiting for {}", p.label));
        told.lock().unwrap().steps = Some(Box::new(say));
        told
    }

    /// The session is with `label` from here. One this copy `serves` starts
    /// its clock, and the redeemer of an invite is named at once.
    fn met(&mut self, label: &str, serves: bool, redeems: bool) {
        if serves {
            (self.began, self.said) = (Instant::now(), Instant::now());
        }
        if serves && redeems {
            eprintln!("{label} is joining: sending…");
        }
        self.whom = format!("syncing {label}");
        (
            self.sent,
            self.round,
            self.got,
            self.applied,
            self.preparing,
            self.more,
            self.verifying,
        ) = Default::default();
    }

    /// Say what the session is doing, if it last did [`WAITING`] ago.
    fn say(&mut self) {
        if Instant::now() >= self.said + WAITING {
            self.say_now();
        }
    }

    fn say_now(&mut self) {
        self.said = Instant::now();
        let ((sent, of), (done, all)) = (self.sent, self.applied);
        // A session of more than one round says which, and how far in all.
        let (n, before, total) = self.round;
        let (round, in_all) = match n > 1 || total > of {
            true => (
                format!("round {n}: "),
                format!(", {} of about {total} in all", before + sent),
            ),
            false => Default::default(),
        };
        // What it receives names the round once the peer filled one.
        let taking = match n > 1 || self.more {
            true => format!("round {n}: "),
            false => String::new(),
        };
        // A copy sending nothing says what it applied till the next round's
        // ops come, and then what it has of them, from none: never a bare
        // «syncing X» (da-impts).
        let how = if self.verifying {
            ": verifying that both copies agree".into()
        } else if let Some((n, signed)) = self.preparing {
            let signed = match signed {
                0 => String::new(),
                _ => format!(", {signed} baselines signed"),
            };
            format!(": preparing round {n}: reading what to send{signed}")
        } else if done < all || (all > 0 && of == 0) {
            format!(": {taking}{done} of {all} ops applied")
        } else if sent < of {
            format!(": {round}{sent} of {of} ops sent{in_all}")
        } else if all == 0 && (self.got > 0 || n > 0 && of == 0) {
            format!(": {taking}{} ops received", self.got)
        } else if of > 0 {
            format!(": {round}{of} ops sent{in_all}, waiting for it to apply them")
        } else {
            String::new()
        };
        if !self.whom.is_empty() {
            let s = self.began.elapsed().as_secs();
            let line = format!("{}{how} ({s}s)", self.whom);
            match &self.steps {
                Some(say) => say(line),
                None => eprintln!("{line}"),
            }
        }
    }
}

/// Run `session`, saying what it is doing each [`WAITING`] — from a worker:
/// the session holds its own thread while it applies, and a timer beside it
/// there said nothing for a minute, then every line it had missed at once.
async fn telling<T>(told: &Arc<Mutex<Told>>, session: impl Future<Output = T>) -> T {
    let told = told.clone();
    let saying = tokio::spawn(async move {
        loop {
            let due = told.lock().unwrap().said + WAITING;
            tokio::time::sleep_until(due).await;
            told.lock().unwrap().say();
        }
    });
    let out = session.await;
    saying.abort();
    out
}

/// [`telling`], where there is one to tell.
async fn told_by<T>(told: Option<&Arc<Mutex<Told>>>, session: impl Future<Output = T>) -> T {
    match told {
        Some(told) => telling(told, session).await,
        None => session.await,
    }
}

impl Store for DbStore<'_> {
    /// The label it joins as, else the one its chain knows it by, so a peer
    /// names it as `chain list` does.
    fn label(&self) -> String {
        let db = self.0;
        let mine = || {
            Some(
                db.sync_chain()
                    .ok()?
                    .member(&db.sync_endpoint_id().ok()?)?
                    .label
                    .clone(),
            )
        };
        let (name, username) = self.3;
        name.map(String::from)
            .or_else(mine)
            .unwrap_or_else(|| label(username))
    }

    async fn chain(&self) -> Result<Option<(String, usize)>> {
        let c = self.0.sync_chain()?;
        let members = c.members.iter().filter(|m| m.revoked.is_none()).count();
        Ok(c.exists().then_some((c.id, members)))
    }

    async fn leave(&self, dry_run: bool) -> Result<()> {
        Ok(self.0.sync_chain_leave_alone(dry_run)?)
    }

    async fn vector(&self) -> Result<Vector> {
        Ok(self.0.sync_vector()?)
    }

    async fn ask(&self) -> Result<Ask> {
        Ok(Ask {
            vector: self.0.sync_vector()?,
            provisional: self.0.sync_provisional()?,
            ..Ask::default()
        })
    }

    async fn ops_since(
        &self,
        peer: &str,
        since: &Vector,
        asked: &Runs,
        skip: usize,
        limit: usize,
    ) -> Result<Vec<String>> {
        let ops = self
            .0
            .sync_ops_round(since, asked, false, Some(peer), skip, Some(limit))?;
        // Test knob: a slow read, which the peer waits out between rounds.
        let delay = Duration::from_millis(env("DATUM_SYNC_TEST_SEND_DELAY_MS").unwrap_or(0));
        std::thread::sleep(delay * ops.len() as u32);
        Ok(ops)
    }

    fn beside<T>(&self, beat: impl Future<Output = ()> + Send, work: impl FnOnce() -> T) -> T {
        let rt = tokio::runtime::Handle::current();
        std::thread::scope(|on| {
            on.spawn(|| rt.block_on(beat));
            work()
        })
    }

    async fn sign(&self, since: &Vector, n: usize) -> Result<usize> {
        Ok(self.0.sync_sign_baselines(since, Some(n))?)
    }

    async fn apply(&self, ops: &[String]) -> Result<Applied> {
        // Test knob: a slow apply. The delay BLOCKS the thread, as a slow
        // `sync_apply` does: an async sleep would yield, and the test would
        // pass on the runtime da-039jx replaced.
        let delay = Duration::from_millis(env("DATUM_SYNC_TEST_APPLY_DELAY_MS").unwrap_or(0));
        std::thread::sleep(delay * ops.len() as u32);
        let s = self.0.sync_apply(&ops.join("\n"))?;
        Ok(Applied {
            applied: s.applied,
            already_had: s.already_had,
            conflicts: s.conflicts,
            refused: s.refused,
            held: s.held,
            held_why: s.held_why,
        })
    }

    fn progress(&self, done: usize, of: usize) {
        self.step(|t| t.applied = (done, of));
    }

    fn applying(&self) -> bool {
        let gate = apply_gate(self.0).and_then(|p| File::open(p).ok());
        gate.is_some_and(|f| matches!(f.try_lock_shared(), Err(TryLockError::WouldBlock)))
    }

    fn gives_way(&self, e: &anyhow::Error) -> bool {
        datum_core::db::busy(e.as_ref())
    }

    /// A lock on `<db>.applying`, so the sessions of every process take
    /// turns. Where the filesystem has no locks, none is held.
    async fn apply_gate(&self) -> Result<impl Sized> {
        let Some(path) = apply_gate(self.0) else {
            return Ok(None);
        };
        let gate = File::options().create(true).append(true).open(&path)?;
        loop {
            match gate.try_lock() {
                Ok(()) => return Ok(Some(gate)),
                Err(TryLockError::WouldBlock) => {
                    tokio::time::sleep(Duration::from_millis(100)).await
                }
                Err(TryLockError::Error(_)) => return Ok(None),
            }
        }
    }

    fn round(&self, n: usize, left: usize) {
        self.tell(|t| {
            let before = t.round.1 + t.sent.1;
            t.round = (n, before, t.round.2.max(before + left));
            // The round's received ops count from none (da-impts).
            (t.sent, t.got, t.applied, t.preparing) = Default::default();
        });
    }

    fn preparing(&self, n: usize, signed: usize) {
        self.tell(|t| t.preparing = Some((n, signed)));
    }

    fn more(&self) {
        self.tell(|t| t.more = true);
    }

    fn sent(&self, done: usize, of: usize) {
        // Told op by op: a step once the round's are all sent.
        match done == of {
            true => self.step(|t| t.sent = (done, of)),
            false => self.tell(|t| t.sent = (done, of)),
        }
    }

    fn got(&self, n: usize) {
        self.tell(|t| t.got = n);
    }

    fn serving(&self, peer: &str, on: bool) {
        let served = &mut self.4.borrow_mut().0;
        match on {
            true => served.open(peer),
            false => served.close(peer),
        }
    }

    fn serves(&self, peer: &str) -> bool {
        self.4.borrow().0.has(peer)
    }

    fn carrying(&self, peer: &str, on: bool) {
        let carried = &mut self.4.borrow_mut().1;
        match on {
            true => carried.open(peer),
            false => carried.close(peer),
        }
    }

    fn carries(&self, peer: &str) -> bool {
        self.4.borrow().1.has(peer)
    }

    fn verifying(&self) {
        self.step(|t| t.verifying = true);
    }

    /// Hashed on a connection of its own, off the session's thread, which
    /// sends meanwhile: a big history hashes for minutes (da-0mwws). It
    /// writes, to keep the summed hash's parts (da-9ln3s), waiting for a
    /// lock as the session's connection does: `run`'s [`YIELD`], not 5 s
    /// (da-2l0ha).
    async fn verify(&self, peer: &str, sums: bool) -> Result<String> {
        let (me, peer) = (self.0.sync_endpoint_id()?, peer.to_string());
        let wait: u64 = self
            .0
            .conn()
            .query_row("PRAGMA busy_timeout", [], |r| r.get(0))?;
        let hash = move |db: &Db| -> Result<String> {
            // Test knob: a slow verify, holding its thread as a big one does.
            let delay = env("DATUM_SYNC_TEST_VERIFY_DELAY_S").unwrap_or(0);
            std::thread::sleep(Duration::from_secs(delay));
            Ok(match sums {
                true => db.sync_state_hash_as(Some(&me), Some(&peer))?,
                false => db.sync_state_hash_ordered_as(Some(&me), Some(&peer))?.0,
            })
        };
        match self.0.path().and_then(|p| p.to_str()).map(String::from) {
            Some(path) => {
                tokio::task::spawn_blocking(move || {
                    let db = Db::open_unmigrated(&path)?;
                    db.conn().busy_timeout(Duration::from_millis(wait))?;
                    hash(&db)
                })
                .await?
            }
            None => hash(self.0),
        }
    }

    async fn digest(&self, peer: &str) -> Result<(String, Digest)> {
        Ok(self.0.sync_digest(Some(peer))?)
    }

    async fn held(&self, peer: &str, hids: &[String]) -> Result<Vec<serde_json::Value>> {
        Ok(self.0.sync_held(Some(peer), hids)?)
    }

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
    ) -> Result<bool> {
        let addr = serde_json::to_string(addr)?;
        let records = records.map(|r| r.join("\n"));
        let added = self
            .0
            .sync_handshake(
                peer,
                label,
                &addr,
                invite,
                chain,
                holds,
                records.as_deref(),
                dialed,
            )
            .map_err(refusal)?;
        self.step(|t| t.met(label, !dialed, invite.is_some()));
        if dialed {
            if let Some(welcomed) = self.2.take() {
                welcomed();
            }
        }
        // A copy before da-3zqyv says nothing; recording never stops a sync.
        if version.schema > 0 {
            let said = self.0.sync_record_version(
                peer,
                &version.datum,
                version.schema,
                version.floor,
                None,
            );
            if let Ok(Some(w)) = said {
                eprintln!("⚠ {w}");
            }
        }
        Ok(added)
    }

    async fn records(&self) -> Result<Vec<String>> {
        Ok(self.0.sync_chain_records()?)
    }

    async fn hold(&self, records: &[String]) -> Result<()> {
        Ok(self.0.sync_hold_records(&records.join("\n"))?)
    }

    async fn mark_gave_way(&self) -> Result<()> {
        Ok(self.0.sync_join_gave_way()?)
    }

    async fn marked_gave_way(&self) -> Result<bool> {
        Ok(self.0.sync_join_pending()?.is_some_and(|j| j.gave_way))
    }

    fn version(&self) -> Version {
        let (schema, floor) = datum_core::migrations::said_version();
        Version {
            datum: datum_core::migrations::said_build(),
            schema,
            floor: Some(floor),
        }
    }

    async fn holds(&self) -> Result<u64> {
        Ok(self.0.sync_holds()?)
    }

    async fn record_session(
        &self,
        peer: &str,
        vector: Option<&Vector>,
        verify: Option<bool>,
        error: Option<&anyhow::Error>,
        offline: bool,
        (met, presence): (&[EndpointAddr], &[String]),
    ) -> Result<()> {
        // A session that gave way to a write on this file failed nobody:
        // `run` tries again at its next tick (da-h31wt).
        if error.is_some_and(|e| datum_core::db::busy(e.as_ref())) {
            return Ok(());
        }
        let error = error.map(|e| format!("{e:#}"));
        self.0
            .sync_record_session(peer, vector, verify, error.as_deref(), offline)?;
        if !presence.is_empty() {
            self.0
                .sync_keep_presence(&serde_json::to_string(presence)?)?;
        }
        if met.is_empty() {
            return Ok(());
        }
        Ok(self.0.sync_introduce(&serde_json::to_string(met)?)?)
    }

    async fn known(&self) -> Result<(Vec<EndpointAddr>, Vec<String>)> {
        Ok((known(self.0)?, self.0.sync_presence()?))
    }

    async fn wipe_order(&self, peer: &str) -> Result<Option<Vec<String>>> {
        Ok(self.0.sync_wipe_order(peer)?)
    }

    async fn admitted(&self, peer: &str) -> Result<bool> {
        let chain = self.0.sync_chain()?;
        Ok(chain.member(peer).is_some_and(|m| m.revoked.is_none()))
    }

    async fn wipe(&self, _peer: &str, records: &[String]) -> Result<Option<String>> {
        Ok(self.0.sync_wipe_obey(records)?)
    }

    async fn wiped(&self, peer: &str) -> Result<()> {
        // Said once, by a copy no longer there to say it again: a write
        // holding this file is waited out, not given way to.
        for _ in 0..40 {
            match self.0.sync_wipe_obeyed(peer) {
                Err(e) if datum_core::db::busy(&e) => tokio::time::sleep(YIELD).await,
                done => return Ok(done?),
            }
        }
        Ok(self.0.sync_wipe_obeyed(peer)?)
    }
}

/// The file whose lock is `db`'s one applying session (da-h31wt); none for
/// a database with no file.
pub(crate) fn apply_gate(db: &Db) -> Option<std::path::PathBuf> {
    let mut path = db.path()?.as_os_str().to_owned();
    path.push(".applying");
    Some(path.into())
}

/// A handshake's error, with its kind where it is a [`Refusal`] the wire
/// sends (da-b6xh6).
fn refusal(e: DatumError) -> anyhow::Error {
    // Another process's write held the file past `run`'s YIELD: try again,
    // no failure (da-h31wt). The lock stays its cause, which `run` reads.
    if datum_core::db::busy(&e) {
        return anyhow::Error::from(e).context(Refusal(Why::Busy, "a write holds its file".into()));
    }
    let DatumError::Refused(kind, why) = e else {
        return e.into();
    };
    let kind = match kind {
        CoreRefusal::UnknownInvite => Why::UnknownInvite,
        CoreRefusal::InviteUsed => Why::InviteUsed,
        CoreRefusal::InviteExpired => Why::InviteExpired,
        CoreRefusal::Paused => Why::Paused,
        CoreRefusal::NotMember => Why::NotMember,
    };
    Refusal(kind, why).into()
}

fn addr(p: &Peer) -> Result<EndpointAddr> {
    Ok(serde_json::from_str(&p.addrs)?)
}

/// The peers to sync with: in a chain, those still members, and whose
/// address this copy knows; and those it carries an order to delete their
/// copy to (da-n0uj1.6), which a dial to them carries.
fn synced_peers(db: &Db) -> Result<Vec<Peer>> {
    Ok(db
        .sync_known_peers()?
        .into_iter()
        .filter(|p| addr(p).is_ok())
        .collect())
}

/// Where this copy last saw them: what a ticket lists, and a handshake
/// passes on.
fn known(db: &Db) -> Result<Vec<EndpointAddr>> {
    Ok(synced_peers(db)?
        .iter()
        .filter_map(|p| addr(p).ok())
        .collect())
}

/// Say so if `e` is a session that redeemed an invite and then failed: the
/// two copies are paired, and only the first sync is unfinished — `then`.
fn paired_unfinished(e: &anyhow::Error, then: &str) -> bool {
    match e.downcast_ref::<Lost>() {
        Some(Lost(rep, _)) if rep.redeemed => {
            println!("paired with {}; {then}", rep.label);
            true
        }
        _ => false,
    }
}

// ─── The endpoint ───────────────────────────────────────────────────────────

/// The relay `DATUM_SYNC_RELAY` names, else the one set for `db`'s copy
/// (`sync relay`, da-yts41), else none: n0's.
pub fn relay_of(db: Option<&Db>) -> Result<Option<String>> {
    match std::env::var("DATUM_SYNC_RELAY") {
        Ok(url) => Ok(Some(url)),
        Err(_) => Ok(db.map(Db::sync_relay).transpose()?.flatten()),
    }
}

/// How `db`'s endpoint binds; with no database (a login), by the
/// environment alone.
fn net(db: Option<&Db>) -> Result<Net> {
    Ok(match std::env::var("DATUM_SYNC_BIND") {
        Ok(at) => {
            let at = at.parse::<SocketAddr>().context("DATUM_SYNC_BIND")?;
            // The variable's relay alone: one `sync relay` set is not used here.
            match std::env::var("DATUM_SYNC_RELAY") {
                Ok(url) => Net::RelayAt(url, at),
                Err(_) => Net::Local(at),
            }
        }
        Err(_) => relay_of(db)?.map_or(Net::N0, Net::Relay),
    })
}

async fn bind(db: &Db) -> Result<Endpoint> {
    let ep = datum_sync_wire::bind(db.sync_endpoint_secret()?, &net(Some(db))?).await?;
    Ok(bound(db, ep))
}

fn bound(db: &Db, ep: Endpoint) -> Endpoint {
    // Its sessions are this endpoint's: on a file purged or rekeyed under
    // them they stop, and write nothing into it (da-otz0d). Until the
    // command ends, which unbinds (`commands::sync`).
    db.sync_session_as(Some(&ep.id().to_string()));
    ep
}

fn print_added(rep: &Report) {
    if let Some((old, new)) = &rep.left {
        println!("this copy's own sync chain {old} (just itself) is replaced by sync chain {new}");
    }
    if rep.added {
        println!("added sync peer {} ({})", rep.label, short(&rep.id));
    }
    println!("{rep}");
}

// ─── Commands ───────────────────────────────────────────────────────────────

/// Print how to redeem the invite whose secret is `secret`, and serve until
/// it is redeemed (or expires). `expires_at` is when, on the reader's clock.
/// `datum sync chain invite` has written the invite into the chain, so any
/// member can admit its redeemer: the ticket lists them all.
pub fn offer(db: &Db, secret: &str, expires: Duration, expires_at: &str, qr: bool) -> Result<()> {
    runtime()?.block_on(async {
        let ep = bind(db).await?;
        let link = link(db, ep.addr(), secret, expires)?;
        println!("One-time invite, until {expires_at}. On the other copy run:\n");
        // Quoted: zsh's `extendedglob` reads the `#` as a glob (da-sin5b).
        // The link is a fixed prefix and base32, so it holds no `'`.
        println!("  datum sync chain join '{link}'\n");
        if qr {
            println!("or open the link in a browser, or scan this code with a phone's camera:");
            let code = qrcode::QrCode::new(link.as_bytes())?;
            println!(
                "{}",
                code.render::<qrcode::render::unicode::Dense1x2>().build()
            );
        } else {
            println!("or open the link in a browser.\n");
        }
        let deadline = tokio::time::sleep(expires);
        tokio::pin!(deadline);
        // Every session at once, each saying how far it is: the daemon steps
        // aside for the invite, so this endpoint is the copy's, and served
        // only the redeemer, every other member dialing it through a long
        // join reached no one (da-dwm2y). It expires with none open.
        let mut sessions = FuturesUnordered::new();
        let result = loop {
            tokio::select! {
                _ = &mut deadline, if sessions.is_empty() => break Err(anyhow!("the invite expired unredeemed")),
                incoming = accept(&ep) => {
                    let Some(incoming) = incoming else { break Ok(()) };
                    let ep = &ep;
                    sessions.push(async move {
                        let told = Told::new(String::new());
                        let store = DbStore(db, Some(&told), Cell::new(None), (None, None), Default::default());
                        telling(&told, serve(&store, ep, incoming, &mut None)).await
                    });
                }
                Some(served) = sessions.next() => match served {
                    Ok(rep) => {
                        print_added(&rep);
                        if rep.redeemed { break Ok(()) }
                    }
                    Err(e) => {
                        eprintln!("{e:#}");
                        if paired_unfinished(&e, UNFINISHED) { break Ok(()) }
                    }
                }
            }
        };
        // The others still open end as they would have.
        while let Some(served) = sessions.next().await {
            match served {
                Ok(rep) => print_added(&rep),
                Err(e) => eprintln!("{e:#}"),
            }
        }
        ep.close().await;
        result
    })
}

/// The join link of the invite whose secret is `secret`: this copy's
/// address `me` first, then every member's it knows, any of which admits
/// the redeemer.
fn link(db: &Db, me: EndpointAddr, secret: &str, expires: Duration) -> Result<String> {
    let mut addrs = vec![me];
    addrs.extend(known(db)?);
    let chain = db.sync_chain()?;
    let from = chain
        .member(&db.sync_endpoint_id()?)
        .map(|m| m.label.clone());
    // Whom it admits, and this database's name (da-wm9wb), so a redeemer's
    // join card can say «read only» and name a new database after this one.
    let invite = chain.invite_of(secret);
    let role = invite.map(|(r, _)| r.as_str().to_string());
    let fields = invite
        .and_then(|(_, f)| f.and_then(|f| Some(f.fields.as_ref()?.iter().cloned().collect())));
    let name = db.path().and_then(|p| p.file_stem());
    let about = About {
        from,
        chain: Some(chain.id),
        expires: Some(unix_now() + expires.as_secs()),
        db: name.map(|s| s.to_string_lossy().into_owned()),
        role,
        fields,
        ..Default::default()
    };
    let secret = secret.into();
    Ticket {
        addrs,
        secret,
        about,
    }
    .link()
}

/// [`link`] for a grant (da-n0uj1.4), made without binding: this copy's
/// `sync run` may hold the endpoint. Its address is its id, found as it
/// is online, with the one address or relay it is pinned to, if any.
pub fn grant_link(db: &Db, secret: &str, expires: Duration) -> Result<String> {
    let mut me = EndpointAddr::new(SecretKey::from_bytes(&db.sync_endpoint_secret()?).public());
    match net(Some(db))? {
        Net::N0 => {}
        Net::Local(at) => me = me.with_ip_addr(at),
        Net::Relay(url) | Net::RelayAt(url, _) => {
            me = me.with_relay_url(url.parse().context("not a relay URL")?)
        }
    }
    link(db, me, secret, expires)
}

/// What an agent's code starts with (da-bdyor).
pub const AGENT: &str = "datum-agent:";

/// The code of the agent whose device secret is `device`, hex (da-bdyor): a
/// ticket as [`grant_link`] makes, its secret the device's, saying the label
/// its copies join as, as what, until when (unix seconds), and its own
/// grant to the vault, `vault`.
#[allow(clippy::too_many_arguments)]
pub fn agent_code(
    db: &Db,
    device: &str,
    label: &str,
    role: &str,
    fields: Option<Vec<String>>,
    reads: serde_json::Value,
    expires: Option<u64>,
    vault: Option<serde_json::Value>,
) -> Result<String> {
    let mut t = Ticket::decode(&grant_link(db, device, Duration::ZERO)?)?;
    let about = &mut t.about;
    (about.agent, about.role, about.fields) = (Some(label.into()), Some(role.into()), fields);
    about.reads = Some(reads);
    about.expires = expires;
    about.vault = vault;
    Ok(format!("{AGENT}{}", t.encode()?))
}

/// An agent's code, read (da-bdyor).
pub struct Agent {
    pub device: [u8; 32],
    pub chain: String,
    pub label: Option<String>,
    pub expires: Option<u64>,
    /// Its own grant to the vault, which a restore keeps.
    pub vault: Option<serde_json::Value>,
    ticket: Ticket,
}

impl Agent {
    /// Each refusal one line, with no cause under it (da-esct2): a code cut
    /// or altered, as a paste loses characters, says so, not the decoder's
    /// words.
    pub fn decode(code: &str) -> Result<Agent> {
        let code = datum_sync_wire::unwrapped(code);
        let Some(code) = code.strip_prefix(AGENT) else {
            bail!("not an agent's code (one starts {AGENT}): its person makes one in datum.day's Sync, Integrate with AI");
        };
        let cut = || {
            anyhow!("this agent's code is cut short or altered: paste it whole, from {AGENT} to its last character")
        };
        let ticket = Ticket::decode(code).map_err(|_| cut())?;
        let device = datum_core::db::chain::read_admin_secret(&ticket.secret).ok_or_else(cut)?;
        let a = &ticket.about;
        Ok(Agent {
            device,
            chain: a.chain.clone().ok_or_else(cut)?,
            label: a.agent.clone(),
            expires: a.expires,
            vault: a.vault.clone(),
            ticket,
        })
    }

    /// The join link a copy redeems carrying `proof`, its own standing claim.
    /// Its vault grant is the code's alone: the member dialed never sees it.
    pub fn link(mut self, proof: String) -> Result<String> {
        self.ticket.secret = proof;
        self.ticket.about.vault = None;
        self.ticket.link()
    }
}

/// `datum sync login` (da-mzqs4): wait under this install's device key
/// `secret` for datum.day to send the account it signed in to, `shown` the
/// link to open first; each message to `opens`, whose refusal the page is
/// told, until one is taken or `limit` passes. Then the account record, by
/// the account's public key `record_of` gives, from the pkarr relay
/// (`DATUM_SYNC_PKARR`, else ours then n0's, the newest): the relay's body,
/// or why none was read.
pub fn login<T>(
    secret: [u8; 32],
    nonce: &str,
    limit: Duration,
    shown: impl FnOnce(&str) -> Result<()>,
    opens: impl Fn(&[u8]) -> Result<T>,
    record_of: impl FnOnce(&T) -> [u8; 32],
) -> Result<(T, Result<Vec<u8>>)> {
    runtime()?.block_on(async {
        let ep = datum_sync_wire::bind_login(secret, &net(None)?).await?;
        let to = datum_sync_wire::Login {
            addr: ep.addr(),
            nonce: nonce.into(),
        };
        shown(&to.link()?)?;
        let taken = tokio::time::timeout(limit, datum_sync_wire::login_wait(&ep, opens))
            .await
            .map_err(|_| anyhow!("no sign-in came within {} minutes", limit.as_secs() / 60))??;
        let record = async {
            use iroh::address_lookup::PkarrRelayClient;
            let key = iroh::PublicKey::from_bytes(&record_of(&taken))?;
            // Every relay, ours first (da-7rvvleun): the newest the account
            // signed wins, one that fails is passed over, and an error only
            // where all did.
            let (mut newest, mut failed) = (None::<(u64, Vec<u8>)>, None);
            for r in datum_core::db::account::pkarr_relays() {
                let client = PkarrRelayClient::new(
                    r.url.parse().context("DATUM_SYNC_PKARR")?,
                    ep.tls_config().clone(),
                    ep.dns_resolver()?.clone(),
                );
                match client.resolve(key).await {
                    Ok(p) => {
                        let body = p.to_relay_payload().to_vec();
                        let Some(at) = datum_core::db::account::verified(&body, key.as_bytes())
                        else {
                            continue;
                        };
                        if newest.as_ref().is_none_or(|(n, _)| *n < at) {
                            newest = Some((at, body));
                        }
                    }
                    Err(e) => failed = failed.or(Some(anyhow::Error::from(e))),
                }
            }
            newest.map(|(_, body)| body).ok_or_else(|| {
                failed
                    .unwrap_or_else(|| anyhow!("no pkarr relay holds a record the account signed"))
            })
        }
        .await;
        ep.close().await;
        Ok((taken, record))
    })
}

/// The join link a device signed in to an account redeems to join `chain`
/// through `members` (addresses as JSON) with the invite `secret` carries
/// (da-mzqs4), as datum.day's `accountJoin` builds one; from the account.
pub fn account_ticket(members: &[String], secret: &str, chain: &str) -> Result<String> {
    let addrs = members
        .iter()
        .map(|m| serde_json::from_str(m).context("not a member's address"))
        .collect::<Result<_>>()?;
    Ticket {
        addrs,
        secret: secret.into(),
        about: About {
            from: Some("your account".into()),
            chain: Some(chain.into()),
            expires: Some(unix_now() + 7 * 24 * 3600),
            ..Default::default()
        },
    }
    .link()
}

/// `ticket` with `more` addresses after its own: what a grant's fellow
/// grantees said where they serve (da-kvp9q). One that does not read is left.
pub fn ticket_also(ticket: &str, more: &[serde_json::Value]) -> Result<String> {
    let mut t = Ticket::decode(ticket)?;
    for addr in more {
        if let Ok(addr) = serde_json::from_value::<EndpointAddr>(addr.clone()) {
            if t.addrs.iter().all(|a| a.id != addr.id) {
                t.addrs.push(addr);
            }
        }
    }
    t.link()
}

const UNFINISHED: &str = "the first sync did not finish: run `datum sync`";

/// Who may admit a ticket's redeemer, in words: its maker, and any member.
fn who_admits(t: &Ticket) -> String {
    let from = t.about.from.as_deref().unwrap_or("the inviting device");
    format!("{from} or another device in the chain")
}

/// What else a ticket says it joins (da-wm9wb): the inviting database, and
/// as what, a member, a reader or writer (da-o5o6m), or one of some fields. None for a
/// ticket made before it said either. And the database it joins into here,
/// `here`, named as the inviter names its own (da-kui6j): an agent reading
/// only the inviter's name wrote into a new database of that name, in no chain.
fn joins_as(t: &Ticket, here: &Db) -> String {
    let theirs = t
        .about
        .db
        .as_ref()
        .map(|d| format!(" (its database «{d}»)"));
    let ours = here
        .path()
        .and_then(|p| p.file_stem())
        .map(|d| format!(" into this install's database «{}»", d.to_string_lossy()));
    let db = theirs.unwrap_or_default() + &ours.unwrap_or_default();
    // An agent's code says what its copy reads too (da_jevdt48z), and until when.
    let reads = t.about.reads.as_ref().and_then(chain::Filter::from_json);
    let reads = reads.map(|f| f.reads());
    let role = t
        .about
        .role
        .as_ref()
        .map(|r| match (&t.about.fields, &reads) {
            _ if r == "writer" => format!(
                ", as a writer: it writes {}{}",
                datum_core::db::writer::writes_said(t.about.fields.iter().flatten()),
                reads
                    .as_ref()
                    .map(|w| format!(", and reads {w}"))
                    .unwrap_or_default()
            ),
            (_, Some(_)) if r == "member" => ", as a member: it reads and writes everything".into(),
            (_, Some(w)) => format!(", as a {r}: it reads {w}"),
            (Some(f), _) if f.is_empty() => format!(", as a {r} of no field"),
            (Some(f), _) => format!(", as a {r} of {}", f.join(", ")),
            (None, _) => format!(", as a {r}"),
        });
    let code = t
        .about
        .agent
        .as_ref()
        .map(|_| match until(t.about.expires) {
            Some(at) => format!("; the code expires {at}"),
            None => "; the code never expires".into(),
        });
    db + &role.unwrap_or_default() + &code.unwrap_or_default()
}

/// Until when a ticket's invite holds, on the reader's clock.
fn until(expires: Option<u64>) -> Option<String> {
    let at = jiff::Timestamp::from_second(expires? as i64)
        .ok()?
        .to_rfc3339();
    Some(datum_core::time::on_readers_clock(&at, "%H:%M"))
}

/// `datum sync chain join <ticket>`: store the ticket as this copy's pending
/// join and return (da-4qpwf, vividn: «It should just add the keys and be
/// done»), after one try at the ticket's addresses that waits [`Asked`]'s
/// few seconds to reach one. A member reached admits it and syncs as before,
/// saying how far; none reached, it says it joined and when syncing starts,
/// and `sync run`, the daemon and a bare `sync` redeem it once one answers
/// ([`redeem_pending`]). A copy that may not join (in another chain, with
/// data of its own) is refused before anything is stored, and a refusal no
/// retry changes (a used or expired invite) ends the join saying what to do
/// next (da-0tawk). `held` runs once the join is stored, and says whether a
/// daemon here keeps trying it (da-a2lxa); `admitted` runs once it is
/// welcomed (da-qr7gz). `name`: the label it joins as (`--label`), else
/// [`named`]; `username`: the person's, else the user it runs as (da-xza37).
/// `patience`: how long it keeps trying while no member answers, ending at
/// the first session (`sync restore`'s, da_48bxi54r); zero tries once.
#[allow(clippy::too_many_arguments)]
pub fn connect(
    db: &Db,
    ticket: &str,
    name: Option<&str>,
    username: Option<&str>,
    held: &dyn Fn() -> bool,
    admitted: &dyn Fn(),
    patience: Duration,
) -> Result<()> {
    let ticket = &datum_sync_wire::unwrapped(ticket);
    let t = Ticket::decode(ticket)?;
    let from = t.about.from.as_deref().unwrap_or("the inviting device");
    let who = who_admits(&t);
    runtime()?.block_on(async {
        let told = Told::new(format!("still waiting for {who}"));
        let store = DbStore(
            db,
            Some(&told),
            Cell::new(Some(admitted)),
            (name, username),
            Default::default(),
        );
        may_redeem(&store, &t).await?;
        ensure!(!t.addrs.is_empty(), "the ticket names no address");
        db.sync_join_hold(&PendingJoin {
            ticket: ticket.into(),
            label: name.map(Into::into),
            username: username.map(Into::into),
            from: t.about.from.clone(),
            chain: t.about.chain.clone(),
            expires: t.about.expires,
            role: t.about.role.clone(),
            fields: t.about.fields.clone(),
            ..Default::default()
        })?;
        let kept = held();
        eprintln!(
            "joining {from}'s sync chain{}: trying {who} now",
            joins_as(&t, db)
        );
        let ep = datum_sync_wire::bind_now(db.sync_endpoint_secret()?, &net(Some(db))?).await?;
        let ep = bound(db, ep);
        let ends = Instant::now() + patience;
        let rep = telling(&told, async {
            loop {
                let rep = redeem(&store, &ep, &t, true).await;
                let admitted = |e: &anyhow::Error| {
                    matches!(e.downcast_ref::<Lost>(), Some(Lost(r, _)) if r.redeemed)
                };
                match rep {
                    Err(e) if join_kept(&t, &e) && !admitted(&e) && Instant::now() < ends => {
                        tokio::time::sleep(Duration::from_secs(1)).await
                    }
                    rep => break rep,
                }
            }
        })
        .await;
        let _ = tokio::time::timeout(Duration::from_secs(1), ep.close()).await;
        // Admitted, it says what it is; its peers hear on the next sync.
        let joined =
            "this copy was admitted to its sync chain, but the first sync did not finish: \
                      `datum sync` finishes it";
        let welcomed = rep
            .as_ref()
            .map_or_else(|e| paired_unfinished(e, joined), |_| true);
        let me = db.sync_endpoint_id()?;
        if welcomed && db.sync_chain()?.member(&me).is_some() {
            describe_self(db, name, "cli", username)?;
        }
        // Kept while a retry may change it, saying what a member answered;
        // a refusal no retry changes, or this copy's own (paused), says why.
        match rep {
            // A plain dial's handshake carries no invite, which ends it (da-4qpwf).
            Ok(rep) => {
                db.sync_join_clear()?;
                print_added(&rep)
            }
            Err(e) if welcomed => return Err(e),
            Err(e) if join_kept(&t, &e) => {
                if let Some(said) = answered(&e) {
                    println!("{said}");
                }
                let holds = until(t.about.expires)
                    .map(|at| format!("; the invite holds until {at}"))
                    .unwrap_or_default();
                let retries = if kept {
                    "The sync daemon keeps trying, and `datum sync` tries now"
                } else {
                    "Nothing here keeps trying: run `datum sync` again once a member is online"
                };
                println!("Joined: syncing starts when {who} is online{holds}. {retries}");
            }
            Err(e) => {
                db.sync_join_clear()?;
                return Err(next_step(e, from, &who, t.about.agent.is_some()));
            }
        }
        Ok(())
    })
}

/// Redeem the pending join `j` (da-4qpwf), joining as it was asked to:
/// `sync run`'s and a bare `sync`'s. Admitted, the copy says what it is,
/// and the handshake ended the pending join; refused for good, the join
/// records why and is tried no more.
async fn redeem_pending(db: &Db, ep: &Endpoint, j: &PendingJoin, asked: bool) -> Result<Report> {
    let t = Ticket::decode(&j.ticket)?;
    let (name, username) = (j.label.as_deref(), j.username.as_deref());
    let store = DbStore(
        db,
        None,
        Cell::new(None),
        (name, username),
        Default::default(),
    );
    let rep = redeem(&store, ep, &t, asked).await;
    let admitted = match &rep {
        Ok(_) => true,
        Err(e) => matches!(e.downcast_ref::<Lost>(), Some(Lost(r, _)) if r.redeemed),
    };
    if admitted && db.sync_chain()?.member(&db.sync_endpoint_id()?).is_some() {
        describe_self(db, name, "cli", username)?;
    }
    match &rep {
        Ok(_) => db.sync_join_clear()?,
        Err(e) if !admitted && !retries(&t, e) => db.sync_join_refused(&format!("{e:#}"))?,
        _ => {}
    }
    rep
}

/// A join that failed, as one line: why, and what to do next — by the
/// failure's kind, never its words (da-b6xh6). An agent's restore, `agent`,
/// holds no chain for `sync status` to show: a member's refusal of it says
/// its own fix, where one is its person's (da-esct2).
fn next_step(e: anyhow::Error, from: &str, who: &str, agent: bool) -> anyhow::Error {
    let next = match failure(&e) {
        Some(Failure::Refused(Why::Other | Why::NotMember)) if agent => return e,
        Some(Failure::Refused(Why::UnknownInvite | Why::InviteUsed | Why::InviteExpired)) => {
            format!("ask {from} for a fresh invite")
        }
        // Its words say «this copy», read on the redeemer's terminal.
        Some(Failure::Refused(Why::Paused)) => format!(
            "sync is paused on {from}, not on this copy: resume it there (`datum sync \
             resume`, or tap «sync paused» on datum.day) and join again"
        ),
        Some(Failure::Refused(Why::Busy)) => format!("join again once {from} is done"),
        Some(Failure::Refused(Why::Other | Why::NotMember)) => {
            "`datum sync status` shows where this copy stands".into()
        }
        Some(Failure::Unreachable | Failure::TimedOut) => format!(
            "{who} did not answer: open datum.day on that database (or run \
             `datum sync chain invite` there) and join again, or ask it for a fresh invite"
        ),
        // Its own words say it already.
        Some(Failure::Late | Failure::Protocol | Failure::Refused(Why::Wiped | Why::Upgrade))
        | None => return e,
    };
    anyhow!("{e:#}. Next: {next}")
}

/// Where the `sync run` serving a database takes asks to sync now
/// (da-tltjj): a socket beside it. A database with no file has none.
fn asks(db: &Db) -> Option<std::path::PathBuf> {
    let path = db.conn().path().filter(|p| !p.is_empty())?;
    let mut path = std::fs::canonicalize(path).ok()?.into_os_string();
    path.push(".sync");
    Some(path.into())
}

/// What `datum sync` says of one session with `p`, which took `took`
/// (da-a4fxr): whether it failed, its line, and the line `-v` adds. One
/// it never reached is offline, with when it was last seen, its words in
/// the `-v` line, and no failure (da-9d6uy, vividn: «offline isn't a
/// failure»); nor is a busy one, which syncs with this copy once done
/// (da-h31wt). Neither synced, which [`ended`] counts.
fn said(p: &Peer, rep: &Result<Report>, took: Duration) -> (bool, String, String) {
    let offline = rep
        .as_ref()
        .is_err_and(|e| failure(e) == Some(Failure::Unreachable));
    let line = match rep {
        // Its words name the member, and say what to do (da-52vdj).
        Ok(rep) => rep.to_string(),
        // Its words name the member, and say what to do (da-ryhmi).
        Err(e) if failure(e) == Some(Failure::Refused(Why::Upgrade)) => e.to_string(),
        Err(e) if wiped(rep) => format!(
            "{}: {}",
            p.label,
            e.to_string().trim_start_matches("refused: ")
        ),
        Err(_) if offline => match &p.last_seen {
            Some(at) => format!(
                "{}: offline, last seen {}",
                p.label,
                datum_core::time::on_readers_clock(at, "%H:%M")
            ),
            None => format!("{}: offline, never seen", p.label),
        },
        Err(e) => format!("{}: {e:#}", p.label),
    };
    // Across a sync floor no entry synced: a failure until one updates.
    let floor = rep.as_ref().is_ok_and(|r| r.floor.is_some());
    let failed =
        floor || !offline && !wiped(rep) && rep.as_ref().is_err_and(|e| failure(e) != Some(BUSY));
    // A dial that never connected (offline, or refused at the handshake)
    // has no route to say.
    let route = match rep {
        Ok(rep) => rep.route.clone().map(|r| match rep.kept {
            true => format!("{r}, on the connection kept"),
            false => r,
        }),
        Err(e) => e.downcast_ref::<Lost>().and_then(|l| l.0.route.clone()),
    };
    let why = rep.as_ref().err().filter(|_| offline);
    let more: Vec<String> = route
        .into_iter()
        .chain([format!("{took:.1?}")])
        .chain(why.map(|e| format!("{e:#}")))
        .collect();
    (failed, line, format!("  {}", more.join(" · ")))
}

/// Whether a session synced: one across a sync floor moved the chain's
/// records alone (da-52vdj), and one that carried the order to delete a
/// copy did what it was for.
fn synced(rep: &Result<Report>) -> bool {
    rep.as_ref().is_ok_and(|r| r.floor.is_none()) || wiped(rep)
}

/// Whether a dial carried the chain's order that the peer delete its copy,
/// and the peer did (da-n0uj1.6): what the session was for, and no failure.
fn wiped(rep: &Result<Report>) -> bool {
    rep.as_ref()
        .is_err_and(|e| failure(e) == Some(Failure::Refused(Why::Wiped)))
}

/// One session's line, as `sync run` answers an ask (after a line of how
/// many sessions it opened): whether it synced, and what `datum sync`
/// prints of it, `-v`'s line too.
fn answer(p: &Peer, rep: &Result<Report>, took: Duration) -> String {
    let (failed, line, verbose) = said(p, rep, took);
    let synced = synced(rep);
    serde_json::json!({ "ok": !failed, "synced": synced, "line": line, "verbose": verbose })
        .to_string()
        + "\n"
}

/// How `datum sync` ends, of `of` sessions: an error when one failed, or
/// when none synced — every member offline or busy (da-9d6uy, vividn: «a bare
/// `datum sync` should fail if no sync is successful»). That one is
/// [`NoneSynced`], which a vault's exchange answers (da_4b9wpna5).
fn ended(failed: usize, synced: usize, of: usize) -> Result<()> {
    ensure!(failed == 0, "{failed} of {of} peer(s) failed");
    ensure!(synced > 0, NoneSynced(of));
    Ok(())
}

/// No session failed and none synced: every member offline or busy.
#[derive(Debug)]
pub struct NoneSynced(pub usize);

impl std::fmt::Display for NoneSynced {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "none of {} peer(s) synced", self.0)
    }
}

impl std::error::Error for NoneSynced {}

/// After the dials: one of them may have passed its address on.
fn print_no_address(db: &Db) -> Result<()> {
    let status = db.sync_status()?;
    for p in &status {
        if let Some(why) = p.no_address(&status) {
            println!("{}: {why}", p.label);
        }
    }
    Ok(())
}

/// `datum sync`: sync with every member once — whom first, then each as
/// its session ends ([`said`]); `verbose` adds the route, the time and an
/// offline one's words, and on stderr each step as the session goes. While a
/// `sync run` serves this copy it asks that to, and prints what its sessions did: a second set of sessions would
/// double the traffic, and bind the endpoint key twice (da-tltjj).
pub fn now_all(db: &Db, verbose: bool) -> Result<()> {
    if let Some(j) = db.sync_join_pending()? {
        return join_now(db, &j);
    }
    let peers = synced_peers(db)?;
    if peers.is_empty() {
        if let Err(e) = db.sync_end_expired_standings() {
            eprintln!("an expired agent code is not ended yet: {e:#}");
        }
        println!("no sync peers: `datum sync chain invite` makes an invite");
        return Ok(());
    }
    let names: Vec<&str> = peers.iter().map(|p| p.label.as_str()).collect();
    println!("syncing with {}", names.join(", "));
    if let Some(daemon) = asks(db).and_then(|p| std::os::unix::net::UnixStream::connect(p).ok()) {
        use std::io::{BufRead, Write};
        eprintln!("this copy's sync daemon is syncing it");
        if verbose {
            (&daemon)
                .write_all(STEPS.as_bytes())
                .context("asking the sync daemon")?;
        }
        let mut lines = std::io::BufReader::new(daemon).lines();
        let stopped = "this copy's sync daemon stopped before it finished: `datum sync` again";
        let garbled =
            "this copy's sync daemon answered what this datum cannot read: is it another build?";
        let mut next = || lines.next().context(stopped)?.context(stopped);
        let of: usize = next()?.parse().context(garbled)?;
        let (mut failed, mut synced) = (0, 0);
        for _ in 0..of {
            let answer = loop {
                let said: serde_json::Value = serde_json::from_str(&next()?).context(garbled)?;
                match said["step"].as_str() {
                    Some(step) => eprintln!("{step}"),
                    None => break said,
                }
            };
            let (ok, line) = (answer["ok"].as_bool(), answer["line"].as_str());
            let (ok, line) = ok.zip(line).context(garbled)?;
            failed += usize::from(!ok);
            // A daemon of a build before da-9d6uy says only `ok`.
            synced += usize::from(answer["synced"].as_bool().unwrap_or(ok));
            println!("{line}");
            if let Some(more) = answer["verbose"].as_str().filter(|_| verbose) {
                println!("{more}");
            }
        }
        print_no_address(db)?;
        return ended(failed, synced, of);
    }
    runtime()?.block_on(async {
        // No wait for the relay: with no network it never comes, and a peer
        // told no relay keeps the one it held (da-d750q).
        let ep = datum_sync_wire::bind_now(db.sync_endpoint_secret()?, &net(Some(db))?).await?;
        let ep = &bound(db, ep);
        // Each said as its session ends, not after the slowest (da-a4fxr).
        let mut dials: FuturesUnordered<_> = peers
            .iter()
            .map(|p| async move {
                // The whole dial, connecting included.
                let start = Instant::now();
                let asked = Asked::now();
                let told = verbose.then(|| Told::steps(p, |line| eprintln!("{line}")));
                let store = &DbStore(
                    db,
                    told.as_deref(),
                    Cell::new(None),
                    (None, None),
                    Rc::default(),
                );
                let session = async { dial(store, ep, addr(p)?, None, Some(&asked)).await };
                let rep = told_by(told.as_ref(), session).await;
                (p, rep, start.elapsed())
            })
            .collect();
        let (mut failed, mut synced) = (0, 0);
        while let Some((p, rep, took)) = dials.next().await {
            let (lost, line, more) = said(p, &rep, took);
            failed += usize::from(lost);
            synced += usize::from(self::synced(&rep));
            println!("{line}");
            if verbose {
                println!("{more}");
            }
        }
        print_no_address(db)?;
        // A member ends a lapsed agent code here too, not at the vault alone
        // (§4.2): after the sessions, so it names what they brought (da_lxjorzhv).
        if let Err(e) = db.sync_end_expired_standings() {
            eprintln!("an expired agent code is not ended yet: {e:#}");
        }
        // Long enough to say goodbye to a live member (0.7 s measured), and
        // not the 3 s it drains a dial no one answered for (da-75rbi).
        let _ = tokio::time::timeout(Duration::from_secs(1), ep.close()).await;
        ended(failed, synced, peers.len())
    })
}

/// `datum sync` on a copy with a pending join (da-4qpwf): try it now, unless
/// this copy's `sync run` serves it, which keeps trying. No member answering
/// is no failure: the copy waits for its first sync.
fn join_now(db: &Db, j: &PendingJoin) -> Result<()> {
    let from = j.from.as_deref().unwrap_or("the inviting device");
    let who = format!("{from} or another device in the chain");
    let agent = Ticket::decode(&j.ticket)?.about.agent.is_some();
    if let Some(why) = &j.refused {
        let next = match agent {
            true => String::new(),
            false => format!(". Next: ask {from} for a new link"),
        };
        bail!("could not join {from}'s sync chain: {why}{next}");
    }
    if asks(db).is_some_and(|p| std::os::unix::net::UnixStream::connect(p).is_ok()) {
        println!(
            "waiting for the first sync: this copy's sync daemon tries {who} until one answers"
        );
        return Ok(());
    }
    println!("joining {from}'s sync chain: trying {who} now");
    let rep = runtime()?.block_on(async {
        let ep = datum_sync_wire::bind_now(db.sync_endpoint_secret()?, &net(Some(db))?).await?;
        let ep = bound(db, ep);
        let rep = redeem_pending(db, &ep, j, true).await;
        let _ = tokio::time::timeout(Duration::from_secs(1), ep.close()).await;
        Ok::<_, anyhow::Error>(rep)
    })?;
    match rep {
        Ok(rep) => print_added(&rep),
        Err(e) if paired_unfinished(&e, UNFINISHED) => {}
        Err(e) if retries(&Ticket::decode(&j.ticket)?, &e) => {
            println!("waiting for the first sync: it starts when {who} is online")
        }
        Err(e) => return Err(next_step(e, from, &who, agent)),
    }
    Ok(())
}

/// `datum sync diff <WHO>`: what this copy and the member `id` hold
/// differently (da-n0ruf). It asks the member, which must be up.
pub fn diff(db: &Db, id: &str) -> Result<Diffed> {
    let peer = synced_peers(db)?.into_iter().find(|p| p.id == id);
    let peer = peer.context("this copy knows no address for it: `datum sync` with it first")?;
    runtime()?.block_on(async {
        let ep = bind(db).await?;
        let found = datum_sync_wire::diff(&DbStore::new(db), &ep, addr(&peer)?).await;
        ep.close().await;
        found
    })
}

/// A session and, for a push, the peer's id and label.
type Session<'a> = Pin<Box<dyn Future<Output = (Option<(String, String)>, Result<Report>)> + 'a>>;

/// How long a peer a push failed to reach is left before the next try:
/// [`RETRY`] after the first failure, twice the last gap after each one
/// after it, up to [`RETRY_CAP`] times it (da-u1ul1) —
/// `DATUM_SYNC_TEST_RETRY_MS` in place of [`RETRY`], for the tests.
fn backoff(last: Option<Duration>) -> Duration {
    let first = env("DATUM_SYNC_TEST_RETRY_MS").map_or(RETRY, Duration::from_millis);
    last.map_or(first, |prev| (prev * 2).min(first * RETRY_CAP))
}

/// `sync run`'s key for a pending join's session, among its peers' ids.
const PENDING_JOIN: &str = "join";

const RETRY: Duration = Duration::from_secs(60);
const RETRY_CAP: u32 = 30;

/// A gap as the log says it: whole minutes as such.
fn gap(d: Duration) -> String {
    match d.as_secs() {
        s if s >= 60 && s % 60 == 0 => format!("{} min", s / 60),
        _ => format!("{d:?}"),
    }
}

/// A line for a `datum sync` that asked, and whether it is a step, which only
/// one that asked for [`STEPS`] reads.
type Said = (bool, String);

/// What `datum sync -v` writes to the run's socket: send each step too. A
/// datum before it (da_3rhgjr9b) writes nothing, and would read a step as garbled.
const STEPS: &str = "steps\n";

/// A push to `p`: its session, tagged with the peer. `asked`, a `datum sync`
/// waiting on it, is told its line as it ends.
fn push<'a>(
    store: &'a DbStore<'a>,
    ep: &'a Endpoint,
    p: Peer,
    asked: Option<tokio::sync::mpsc::UnboundedSender<Said>>,
) -> Session<'a> {
    Box::pin(async move {
        let start = Instant::now();
        let told = asked.clone().map(|to| {
            Told::steps(&p, move |line| {
                let step = serde_json::json!({ "step": line }).to_string() + "\n";
                let _ = to.send((true, step));
            })
        });
        let store = &DbStore(
            store.0,
            told.as_deref(),
            Cell::new(None),
            store.3,
            store.4.clone(),
        );
        // Test knob: this copy slow, as on a loaded box (datum-sync-wire's
        // `serve` waits it too). A dial goes late, so the peer's dial
        // crosses it, and its refusal as busy is heard twice as late, once
        // the session it gave way to has ended (da-le37o).
        let late = env("DATUM_SYNC_TEST_LATE_MS").map(Duration::from_millis);
        let rep = loop {
            if let Some(late) = late {
                tokio::time::sleep(late).await;
            }
            // A person is waiting on an ask's dial, and on no round's.
            let reach = asked.as_ref().map(|_| Asked::now());
            let session = async { dial(store, ep, addr(&p)?, None, reach.as_ref()).await };
            let rep = told_by(told.as_ref(), session).await;
            // Asked, a dial given way to a session between the two copies
            // (da-vj3ly, da-mghh3) waits that session out and dials again,
            // so `datum sync` says this one verified, not that one runs
            // (da-221fe). Refused, that session may be over by now. So
            // does one the peer refused while applying a session this copy
            // dialed it, a tick's push (da-sdrol).
            let busy = rep.as_ref().is_err_and(|e| failure(e) == Some(BUSY));
            if let Some(late) = late.filter(|_| busy) {
                tokio::time::sleep(late * 2).await;
            }
            let gave = rep.as_ref().is_err_and(gave_way);
            let between = || store.serves(&p.id) || store.carries(&p.id);
            if asked.is_none() || !busy || !(gave || between()) {
                break rep;
            }
            while between() {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        };
        if let Some(asked) = asked {
            let _ = asked.send((false, answer(&p, &rep, start.elapsed())));
        }
        (Some((p.id, p.label)), rep)
    })
}

/// `sync run`'s socket for [`asks`], gone with it, and its lock on
/// `<db>.sync.lock`, held while it runs: a second run on the copy is refused,
/// and a socket found with the lock free is a killed run's, and is replaced.
struct Asks {
    listener: tokio::net::UnixListener,
    path: std::path::PathBuf,
    _lock: Option<File>,
}

impl Asks {
    /// Where it cannot listen, `datum sync` dials as it would without it.
    fn listen(db: &Db) -> Result<Option<Self>> {
        let Some(path) = asks(db) else {
            return Ok(None);
        };
        let mut lock = path.clone().into_os_string();
        lock.push(".lock");
        // Where the filesystem has no locks, none is held.
        let lock = File::options().create(true).append(true).open(lock).ok();
        let lock = match lock.as_ref().map(File::try_lock) {
            Some(Ok(())) => lock,
            Some(Err(TryLockError::WouldBlock)) => {
                bail!("another `datum sync run` serves this copy already")
            }
            _ => None,
        };
        let _ = std::fs::remove_file(&path);
        match tokio::net::UnixListener::bind(&path) {
            Ok(listener) => Ok(Some(Asks {
                listener,
                path,
                _lock: lock,
            })),
            Err(e) => {
                eprintln!(
                    "{} not taking asks to sync at {}: {e}",
                    now(),
                    path.display()
                );
                Ok(None)
            }
        }
    }
}

impl Drop for Asks {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// The next ask, or never without a socket.
async fn ask(
    asks: &Option<Asks>,
) -> std::io::Result<(tokio::net::UnixStream, tokio::net::unix::SocketAddr)> {
    match asks {
        Some(asks) => asks.listener.accept().await,
        None => std::future::pending().await,
    }
}

/// How long `sync run` waits for a write lock another connection holds,
/// against every other connection's 5 s (da-lk1s2). Nobody waits on a
/// background apply, so it is the one that gives way: a person's write
/// waits out the sync, and the sync tries again at its next tick.
const YIELD: Duration = Duration::from_millis(250);

/// `datum sync run`: stay up — serve peers, and push to every peer each
/// time this copy's vector moves (a write here, or ops from another peer).
/// A push waits for an earlier one to the same peer to end: its rounds go
/// on while the vectors move, so it carries what is written meanwhile, and
/// a second beside it sends the peer the same ops again (da-ymgiv). A
/// failed push is tried again after [`backoff`], whether or not anything
/// new was written, and the gap grows with each failure until the peer
/// reaches this copy or a push reaches it.
/// It dials every member once it is up, and again when its address changes
/// (its network came back, or moved), so a member that backed off from it
/// hears at once that it is up (da-u1ul1).
///
/// It stops, with an error, once the file's endpoint key is no longer the
/// one it bound: a `db purge` or `sync chain rekey` made it another copy
/// (da-8v7ua), and the daemon starts it again only if that copy is chained.
/// And once the file's schema is not this build's: a newer datum migrated it
/// (da-1tnup). A session open then stops as it does ([`bind`]). And with
/// the error `stop` gives, which it asks every tick: the daemon's, once a
/// `join` or an `invite` takes the database (da-8sah2).
///
/// `up` is told the address it serves at (as JSON), once it has bound.
pub fn run(db: &Db, up: impl Fn(String), stop: impl Fn() -> Result<()>) -> Result<()> {
    runtime()?.block_on(async {
        // Before its bind: a second run would bind the same key (da_hzgdb4vp).
        let asks = Asks::listen(db)?;
        let ep = bind(db).await?;
        up(serde_json::to_string(&ep.addr())?);
        db.conn().busy_timeout(YIELD)?;
        // Its own holds of the write lock past a second, with what they
        // wrote: what a person's write waited on (da-hyem1).
        let long = Duration::from_millis(env("DATUM_SYNC_LONG_HOLD_MS").unwrap_or(1000));
        db.on_long_hold(long, |held, what| {
            eprintln!("{} held the write lock {:.1} s: {what}", now(), held.as_secs_f64())
        });
        let store = &DbStore::new(db);
        eprintln!("datum sync run: {} is up; Ctrl-C to stop", short(&ep.id().to_string()));
        let mut sessions: FuturesUnordered<Session> = FuturesUnordered::new();
        // Per peer, the vector last pushed to it, and when to retry a failed
        // push with the gap it waits.
        let mut pushed: BTreeMap<String, BTreeMap<String, i64>> = BTreeMap::new();
        let mut retry: BTreeMap<String, (Instant, Duration)> = BTreeMap::new();
        let mut busy: BTreeMap<String, Instant> = BTreeMap::new();
        // The pushes open: a tick's and an ask's can be open to one peer.
        let mut open = Open::default();
        let (mut mine, mut seen) = (ep.watch_addr(), ep.addr());
        let mut tick = tokio::time::interval(Duration::from_millis(500));
        let mut stopping = None;
        // When it last ended the agent codes past their expiry (§4.2).
        let mut ended: Option<Instant> = None;
        let ctrl_c = tokio::signal::ctrl_c();
        tokio::pin!(ctrl_c);
        loop {
            tokio::select! {
                _ = &mut ctrl_c => break,
                Ok(at) = mine.updated() => {
                    if std::mem::replace(&mut seen, at.clone()) == at {
                        continue;
                    }
                    eprintln!("{} this copy's address changed: dialing every member", now());
                    pushed.clear();
                    // Due now, each keeping its gap: the address moves when
                    // the network goes down too, and a peer down all along
                    // fails again at the gap it had reached.
                    for (at, _) in retry.values_mut() {
                        *at = Instant::now();
                    }
                }
                // `datum sync` asks to sync now: every member, backing off
                // or not, each session's line answered as it ends.
                Ok((asked, _)) = ask(&asks) => {
                    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Said>();
                    tokio::spawn(async move {
                        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
                        let (asks, mut asked) = asked.into_split();
                        let (mut asks, mut line) = (BufReader::new(asks), String::new());
                        let (mut read, mut steps) = (false, false);
                        loop {
                            tokio::select! {
                                // The ask first, so no step goes unsent for being
                                // said before it is read. No line, a datum that
                                // writes none or one gone, asks for no steps.
                                biased;
                                _ = asks.read_line(&mut line), if !read => {
                                    (read, steps) = (true, line == STEPS);
                                }
                                said = rx.recv() => {
                                    let Some((step, line)) = said else { return };
                                    if (!step || steps) && asked.write_all(line.as_bytes()).await.is_err() {
                                        return;
                                    }
                                }
                            }
                        }
                    });
                    let peers = match db.sync_paused()? {
                        Some(_) => Vec::new(),
                        None => synced_peers(db)?,
                    };
                    let _ = tx.send((false, format!("{}\n", peers.len())));
                    let vector = db.sync_vector()?;
                    for p in peers {
                        pushed.insert(p.id.clone(), vector.clone());
                        open.open(&p.id);
                        sessions.push(push(store, &ep, p, Some(tx.clone())));
                    }
                }
                Some(incoming) = accept(&ep) => {
                    let ep = &ep;
                    sessions.push(Box::pin(async move {
                        (None, serve(store, ep, incoming, &mut None).await)
                    }));
                }
                Some((peer, rep)) = sessions.next() => {
                    if let Some((id, _)) = &peer {
                        open.close(id);
                    }
                    match (rep, peer) {
                        // Across a sync floor only the chain's records moved
                        // (da-52vdj): said as a refusal was, and a member
                        // dialed is tried again as after a failure, until
                        // one of the two updates.
                        (Ok(rep), peer) if rep.floor.is_some() => {
                            match peer {
                                Some((id, _)) => {
                                    let wait = backoff(retry.get(&id).map(|r| r.1));
                                    eprintln!("{} {rep}; next try in {}", now(), gap(wait));
                                    pushed.remove(&id);
                                    retry.insert(id, (Instant::now() + wait, wait));
                                }
                                None => eprintln!("{} {rep}", now()),
                            }
                        }
                        (Ok(rep), _) => {
                            // A peer that reached us, or we it, is up again.
                            retry.remove(&rep.id);
                            busy.remove(&rep.id);
                            let kept = if rep.kept { " (on the connection kept)" } else { "" };
                            println!("{} {rep}{kept}", now());
                        }
                        // A write held this copy's file past YIELD: every peer
                        // not backing off for being unreachable is tried again
                        // at the next tick. sync_net's
                        // `run_gives_way_to_a_write_holding_its_file_and_tries_again_at_once`.
                        // A peer's file held is its refusal as busy, the next
                        // arm: the peer gives way in its own `run` and pushes
                        // (`a_peer_held_by_a_write_comes_back_for_the_change_itself`).
                        // One this copy waits on as busy is tried too: this may
                        // be its coming back, and it now waits on this copy
                        // (da_q83dt8d4).
                        (Err(e), _) if datum_core::db::busy(e.as_ref()) => {
                            eprintln!("{} gave way to a write: {e:#}", now());
                            pushed.clear();
                            busy.clear();
                        }
                        // It carried the chain's order that the peer delete
                        // its copy, and the peer did (da-n0uj1.6).
                        (Err(e), Some((id, label))) if failure(&e) == Some(Failure::Refused(Why::Wiped)) => {
                            retry.remove(&id);
                            println!("{} {label}: {}", now(), e.to_string().trim_start_matches("refused: "));
                        }
                        // A copy applying refused it, here or there: no failure.
                        // The one applying pushes once done; a push is tried
                        // again after the first gap, which does not grow
                        // (da-h31wt), or at once after any session with it.
                        (Err(e), peer) if failure(&e) == Some(BUSY) => {
                            if let Some((id, label)) = peer {
                                pushed.remove(&id);
                                // No wait while a session served to it
                                // carries this copy's ops: it pushes once
                                // that ends (da-vj3ly). Nor for a dial given
                                // way to that session once it has ended: it
                                // may have ended giving way to a write here,
                                // and its peer then waits on this copy
                                // (da-le37o).
                                if !store.serves(&id) && !gave_way(&e) {
                                    let wait = backoff(None);
                                    eprintln!("{} {label} is busy: next push in {} at the latest", now(), gap(wait));
                                    busy.insert(id, Instant::now() + wait);
                                }
                            // Applying, this copy refused a dial, saying it
                            // syncs again once done. What it applies may move
                            // its vector nowhere and so ask no push: it owes
                            // one to every member, the next tick it is not
                            // applying, a member it holds off from too
                            // (da-uzyih.4927).
                            } else if refused_applying(&e) {
                                eprintln!("{} {e}: pushing to every member once done", now());
                                pushed.clear();
                                busy.clear();
                            }
                        }
                        // A session lost past the handshake names its peer.
                        (Err(e), None) => match e.downcast_ref::<Lost>() {
                            Some(Lost(rep, _)) => eprintln!("{} {}: {e:#}", now(), rep.label),
                            None => eprintln!("{} incoming: {e:#}", now()),
                        },
                        (Err(e), Some((id, label))) => {
                            let wait = backoff(retry.get(&id).map(|r| r.1));
                            eprintln!("{} {label}: {e:#}; next try in {}", now(), gap(wait));
                            pushed.remove(&id);
                            retry.insert(id, (Instant::now() + wait, wait));
                        }
                    }
                }
                // The sessions in flight get a few seconds first: one may
                // have just deleted this copy, as its chain ordered, and
                // says so to the member as it ends (da-n0uj1.6).
                _ = tick.tick() => {
                    if let Err(e) = db.sync_endpoint_secret().map_err(Into::into).and_then(|_| stop()) {
                        let since = *stopping.get_or_insert_with(Instant::now);
                        if !sessions.is_empty() && since.elapsed() < Duration::from_secs(2) {
                            continue;
                        }
                        // As `datum sync`'s close (da-75rbi): a stop with a
                        // member offline waits out the 3 s of the dial no
                        // one answered, past the 2 s above (da-n6rhn).
                        let _ = tokio::time::timeout(Duration::from_secs(1), ep.close()).await;
                        return Err(e);
                    }
                    if ended.is_none_or(|t| t.elapsed() >= Duration::from_secs(60)) {
                        ended = Some(Instant::now());
                        if let Err(e) = db.sync_end_expired_standings() {
                            eprintln!("{} an expired agent code is not ended yet: {e:#}", now());
                        }
                    }
                    // What a command spooled while another held the lock (da-9q3fr).
                    match db.drain_spool() {
                        Ok(d) => {
                            if d.landed > 0 {
                                println!("{} wrote {} queued change(s)", now(), d.landed);
                            }
                            if d.wiped > 0 {
                                println!("{} dropped {} queued change(s) made before the sync chain's purge", now(), d.wiped);
                            }
                            if let Some(e) = d.stuck {
                                eprintln!("{} queued changes wait: {e:#}", now());
                            }
                            for p in d.set_aside {
                                eprintln!("{} a queued change could not be read: set aside in {}", now(), p.display());
                            }
                        }
                        Err(e) => eprintln!("{} queued changes wait: {e:#}", now()),
                    }
                    // Paused (da-wlbyx), it idles: an incoming session's
                    // handshake refuses, and nothing is pushed. Applying, it
                    // waits: each push would bring the same ops (da-h31wt).
                    let paused = db.sync_paused()?;
                    let peers = match paused {
                        Some(_) => Vec::new(),
                        None if store.applying() => Vec::new(),
                        None => synced_peers(db)?,
                    };
                    // A pending join, until a member admits it (da-4qpwf).
                    let join = match paused {
                        Some(_) => None,
                        None => db.sync_join_pending()?.filter(|j| j.refused.is_none()),
                    };
                    let due = |id: &str| {
                        retry.get(id).is_some_and(|r| r.0 > Instant::now())
                            || busy.get(id).is_some_and(|at| *at > Instant::now())
                    };
                    if let Some(j) = join.filter(|_| !due(PENDING_JOIN) && !open.has(PENDING_JOIN)) {
                        open.open(PENDING_JOIN);
                        let ep = &ep;
                        sessions.push(Box::pin(async move {
                            let from = j.from.as_deref().unwrap_or("the inviting device");
                            let label = format!("joining {from}'s sync chain");
                            (Some((PENDING_JOIN.into(), label)), redeem_pending(db, ep, &j, false).await)
                        }));
                    }
                    let vector = db.sync_vector()?;
                    for p in peers {
                        let waiting = retry.get(&p.id).is_some_and(|r| r.0 > Instant::now())
                            || busy.get(&p.id).is_some_and(|at| *at > Instant::now());
                        // Nor while serving it: that session carries it too.
                        let held = open.has(&p.id) || store.serves(&p.id);
                        if waiting || held || pushed.get(&p.id) == Some(&vector) {
                            continue;
                        }
                        pushed.insert(p.id.clone(), vector.clone());
                        open.open(&p.id);
                        sessions.push(push(store, &ep, p, None));
                    }
                }
            }
        }
        ep.close().await;
        Ok(())
    })
}

/// What [`run_aside`]'s stop says: step aside.
#[derive(Debug)]
struct Aside;

impl std::fmt::Display for Aside {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("stepping aside")
    }
}

impl std::error::Error for Aside {}

/// [`run`] in the foreground, stepping aside while `aside`: a `join` or
/// an `invite` at work on the database, which the daemon's run stops for
/// (da-x5ynh). It unbinds, waits for it to end and binds again, so no two
/// processes hold one endpoint key. Ctrl-C ends it waiting too.
pub fn run_aside(db: &Db, up: impl Fn(String), aside: impl Fn() -> bool) -> Result<()> {
    loop {
        if aside() {
            eprintln!(
                "{} a `datum sync chain join` or `invite` is at work on this database: stepping aside until it ends",
                now()
            );
            let ended = runtime()?.block_on(async {
                let ctrl_c = tokio::signal::ctrl_c();
                tokio::pin!(ctrl_c);
                let mut tick = tokio::time::interval(Duration::from_millis(500));
                loop {
                    tokio::select! {
                        _ = &mut ctrl_c => return true,
                        _ = tick.tick() => if !aside() { return false },
                    }
                }
            });
            if ended {
                return Ok(());
            }
        }
        match run(db, &up, || if aside() { Err(Aside.into()) } else { Ok(()) }) {
            Err(e) if e.is::<Aside>() => {}
            done => return done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tick's push and an ask's open to one peer at once (da-ymgiv): the
    /// peer stays held until both have ended, not only the first.
    #[test]
    fn a_peer_with_two_sessions_open_is_held_until_both_end() {
        let mut open = Open::default();
        open.open("p");
        open.open("p");
        open.close("p");
        assert!(open.has("p"), "one session still runs");
        open.close("p");
        assert!(!open.has("p"));
        open.close("p");
        assert!(!open.has("p"), "a close with none open holds nothing");
    }

    /// datum.day's store reads the kind the CLI prints (core's name) as the
    /// wire's: each kind is named alike in both (da-b6xh6).
    #[test]
    fn a_refusals_kind_is_named_alike_in_core_and_on_the_wire() {
        use CoreRefusal::*;
        for kind in [UnknownInvite, InviteUsed, InviteExpired, Paused, NotMember] {
            let e = refusal(DatumError::Refused(kind, String::new()));
            let wire = e.downcast_ref::<Refusal>().unwrap().0;
            assert_eq!(serde_json::json!(kind), serde_json::json!(wire));
        }
    }

    /// A handshake naming no relay keeps the one the peer's row held, and one
    /// naming a relay replaces it, in the JSON iroh writes (da-d750q).
    #[test]
    fn a_peer_told_no_relay_keeps_the_one_it_held() {
        let db = Db::open_in_memory().unwrap();
        let peer = iroh::SecretKey::from_bytes(&[1; 32]).public();
        let told = |sent: EndpointAddr| {
            let json = serde_json::to_string(&sent).unwrap();
            let id = peer.to_string();
            db.sync_handshake(&id, "peer", &json, None, None, 0, None, true)
                .unwrap();
            let stored = addr(&db.sync_peers().unwrap()[0]).unwrap();
            stored.addrs.into_iter().collect::<Vec<_>>()
        };
        let relay = |url: &str| iroh::TransportAddr::Relay(url.parse().unwrap());
        let ip = |at: &str| iroh::TransportAddr::Ip(at.parse().unwrap());
        let bare = EndpointAddr::new(peer);

        let first = bare
            .clone()
            .with_relay_url("https://one.example/".parse().unwrap());
        assert_eq!(vec![relay("https://one.example/")], told(first));
        let moved = bare.clone().with_ip_addr("192.0.2.1:1".parse().unwrap());
        let kept = told(moved);
        assert!(kept.contains(&relay("https://one.example/")), "{kept:?}");
        assert!(kept.contains(&ip("192.0.2.1:1")), "{kept:?}");
        let another = bare.with_relay_url("https://two.example/".parse().unwrap());
        assert_eq!(vec![relay("https://two.example/")], told(another));
    }

    /// A push that fails waits a minute, then twice as long after each
    /// failure, never more than half an hour (da-u1ul1).
    #[test]
    fn a_failed_push_waits_twice_as_long_each_time_up_to_half_an_hour() {
        let mut last = None;
        let minutes: Vec<String> = (0..8)
            .map(|_| {
                last = Some(backoff(last));
                gap(last.unwrap())
            })
            .collect();
        let want = ["1", "2", "4", "8", "16", "30", "30", "30"].map(|m| format!("{m} min"));
        assert_eq!(minutes, want);
    }
}
