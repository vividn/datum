//! The wire crate in datum.day's sync worker (`web/src/lib/sync.worker.ts`,
//! da-6kpj5). The store is the real CLI: every read and write is a `datum
//! sync …` command the worker runs through the page's database runner, so
//! no storage logic exists in the browser apart from the CLI's own.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use anyhow::Result;
use futures_util::future::{AbortHandle, Abortable};
use js_sys::{Array, Function, Promise, Reflect};
use serde::Deserialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

use super::*;

fn js(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

fn text(v: &JsValue, key: &str) -> String {
    Reflect::get(v, &key.into())
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default()
}

/// The CLI, as the worker hands it over, one [`Node::session`]'s: `run(argv,
/// stdin, peer)` resolves to a process's `{code, stdout, stderr}`; `progress(done, of)` hears an
/// apply's, and `serving(peer, on, dialed)` a served session begin and end,
/// or with `dialed` one it dialed past its handshake (da-6boja);
/// `tried(addr, label, error, busy)` a redeem's dial fail (da_darmwrph).
#[derive(Clone)]
struct Cli {
    run: Function,
    progress: Function,
    serving: Function,
    tried: Function,
    /// The endpoint its node is bound as.
    id: String,
    /// What its Hello says it is: a join's name from then on (da-uyyyg).
    label: Rc<RefCell<String>>,
    version: Version,
    /// The sessions open, dialed and served, and whether one is a join,
    /// which has the page to itself ([`Node::turn`]).
    open: Rc<Cell<usize>>,
    joining: Rc<Cell<bool>>,
    /// The page's own dials ([`Node::dial`]) by peer, while there are any.
    dialing: Rc<RefCell<BTreeMap<String, Dialing>>>,
    /// Whom this session is with, once known, for the page to time its runs by.
    peer: RefCell<Option<String>>,
    /// Where this session is, for a stall to say ([`Cli::run`]): its round,
    /// the ops received in it, and the ops applied of those it brings.
    at: Cell<(usize, usize, usize, usize)>,
}

/// A process the page's session waits on may take this many [`idle`]s, five
/// minutes, before the session ends as stalled (da_immyclv1): its peer hears
/// a BUSY meanwhile and never times out. A big history's verify, one process, takes minutes (da-0mwws).
const STALL_IDLES: u32 = 5;

/// The page's own dial to one peer. Until it is past its handshake a session
/// served to that peer ends it (da-gvia0). Of two copies dialing each other the lower
/// endpoint id's dial goes on, as natively (da-vj3ly), once it has reached
/// the peer: until then the peer's dial is the one that did, and a copy
/// that serves nothing, a `datum sync` with no daemon, never answers this
/// one, which refused it at every pull (da-jr2gp).
struct Dialing {
    /// Past its handshake: never given way.
    carried: bool,
    /// Its connection is up, new or kept.
    reached: bool,
    /// Once a new connection reached the peer: closed as busy, which the
    /// peer records as nothing (da-h31wt).
    conn: Option<Connection>,
    abort: AbortHandle,
    _turn: Turn,
}

/// How long a join refused as busy goes on trying ([`Node::connect`]).
const JOIN_WAITS: Duration = Duration::from_secs(30);

/// A dialed session's place among those open, or a `join`'s, alone.
struct Turn {
    open: Rc<Cell<usize>>,
    join: Option<Rc<Cell<bool>>>,
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.open.set(self.open.get() - 1);
        if let Some(joining) = &self.join {
            joining.set(false);
        }
    }
}

impl Cli {
    /// Whether the page's dial `d` to `peer` goes on as `peer`'s session
    /// arrives: past its handshake, or reached and the lower id.
    fn goes_on(&self, d: &Dialing, peer: &str) -> bool {
        d.carried || (d.reached && self.id.as_str() < peer)
    }

    /// stdout of `datum <argv>`, or its stderr as the error: a [`Refusal`]
    /// when stdout names its [`Why`], as `sync handshake`'s does (da-b6xh6).
    ///
    /// A `sync` command runs `--as` this node's endpoint: on a database
    /// purged or rekeyed under an open session it fails, and writes nothing
    /// (da-otz0d).
    async fn run(&self, argv: &[&str], stdin: Option<&str>) -> Result<String> {
        let whole = argv;
        let as_me = ["--as", self.id.as_str()];
        let (head, tail) = argv.split_at(1.min(argv.len()));
        let as_me = if head == ["sync"] { &as_me[..] } else { &[] };
        let argv = head.iter().chain(as_me).chain(tail);
        let args: Array = argv.map(|a| JsValue::from_str(a)).collect();
        let stdin = stdin.map_or(JsValue::UNDEFINED, JsValue::from_str);
        let done = self
            .run
            .call3(
                &JsValue::NULL,
                &args,
                &stdin,
                &self.peer.borrow().clone().into(),
            )
            .map_err(|e| anyhow!("{e:?}"))?;
        let limit = STALL_IDLES * idle();
        let Ok(out) = timeout(limit, JsFuture::from(Promise::from(done))).await else {
            let step = match whole {
                ["sync", "pipe", step, ..] => step.to_string(),
                _ => whole.join(" "),
            };
            let (round, got, applied, of) = self.at.get();
            let why = format!(
                "stalled in round {round}, {step}: {got} ops received, {applied} of {of} applied; \
                 nothing moved for {:.0}s",
                limit.as_secs_f32()
            );
            return Err(Failed(Failure::TimedOut, why).into());
        };
        let out = out.map_err(|e| anyhow!("{e:?}"))?;
        let code = Reflect::get(&out, &"code".into())
            .ok()
            .and_then(|c| c.as_f64());
        if code != Some(0.0) {
            let err = text(&out, "stderr");
            // main prints «Error: », the REPL «error: » (da-16d3s).
            let err = err.trim();
            let why = err
                .strip_prefix("Error: ")
                .or_else(|| err.strip_prefix("error: "))
                .unwrap_or(err)
                .to_string();
            return Err(match serde_json::from_str(text(&out, "stdout").trim()) {
                Ok(kind) => Refusal(kind, why).into(),
                Err(_) => anyhow!(why),
            });
        }
        Ok(text(&out, "stdout"))
    }
}

#[derive(Deserialize)]
struct Summary {
    applied: usize,
    #[serde(default)]
    already_had: usize,
    #[serde(default)]
    held: usize,
    #[serde(default)]
    held_why: Option<String>,
    conflicts: usize,
    refused: Vec<String>,
}

impl Store for Cli {
    fn label(&self) -> String {
        self.label.borrow().clone()
    }

    /// `chain list` names no chain where `sync status` names none: in
    /// none, joining one, or one a purge dissolved (da-tvv4j).
    async fn chain(&self) -> Result<Option<(String, usize)>> {
        let all: serde_json::Value =
            serde_json::from_str(&self.run(&["sync", "chain", "list", "--json"], None).await?)?;
        let Some(id) = all["chain"].as_str() else {
            return Ok(None);
        };
        let members = all["members"]
            .as_array()
            .map_or(0, |m| m.iter().filter(|m| m["revoked"].is_null()).count());
        Ok(Some((id.to_string(), members)))
    }

    async fn leave(&self, dry_run: bool) -> Result<()> {
        let argv: &[&str] = match dry_run {
            true => &["sync", "chain", "leave", "--alone", "--dry-run"],
            false => &["sync", "chain", "leave", "--alone"],
        };
        self.run(argv, None).await.map(drop)
    }

    async fn vector(&self) -> Result<Vector> {
        Ok(serde_json::from_str(
            &self.run(&["sync", "pipe", "vector"], None).await?,
        )?)
    }

    async fn ask(&self) -> Result<Ask> {
        Ok(serde_json::from_str(
            &self
                .run(&["sync", "pipe", "vector", "--provisional"], None)
                .await?,
        )?)
    }

    async fn ops_since(
        &self,
        peer: &str,
        since: &Vector,
        asked: &Runs,
        skip: usize,
        limit: usize,
    ) -> Result<Vec<String>> {
        let (since, limit) = (serde_json::to_string(since)?, limit.to_string());
        let skip = skip.to_string();
        let mut argv = vec![
            "sync",
            "pipe",
            "ops",
            "--since",
            &since,
            "--no-overlap",
            "--peer",
            peer,
            "--limit",
            &limit,
        ];
        if skip != "0" {
            argv.extend(["--skip", &skip]);
        }
        let asked = serde_json::to_string(asked)?;
        if asked != "{}" {
            argv.extend(["--asked", &asked]);
        }
        let out = self.run(&argv, None).await?;
        Ok(out
            .lines()
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect())
    }

    async fn apply(&self, ops: &[String]) -> Result<Applied> {
        let out = self
            .run(&["sync", "pipe", "apply", "--json"], Some(&ops.join("\n")))
            .await?;
        let s: Summary = serde_json::from_str(&out)?;
        Ok(Applied {
            applied: s.applied,
            already_had: s.already_had,
            conflicts: s.conflicts,
            refused: s.refused,
            held: s.held,
            held_why: s.held_why,
        })
    }

    fn yields(&self) -> bool {
        true
    }

    /// A session served while a join runs is refused as busy, no failure, as
    /// natively while a copy applies (da-h31wt): the join has its turn. Any
    /// other runs beside those open (da_vyivb6v4), its handshake waiting
    /// behind their processes with a BUSY sent.
    fn applying(&self) -> bool {
        self.joining.get()
    }

    /// A copy that dialed without serving (a bare `datum sync`) is dialed
    /// back by no one: the native words promised that (da-qlffb).
    fn busy_why(&self) -> &'static str {
        "is joining a sync chain; sync again once it has"
    }

    /// A page's dial has waited its turn ([`Node::turn`]): a session served
    /// since is the one refused, never the dial (da-tqg19).
    fn dial_busy(&self) -> bool {
        false
    }

    fn serving(&self, peer: &str, on: bool) {
        self.peer.replace(Some(peer.into()));
        let open = self.open.get();
        self.open.set(if on { open + 1 } else { open - 1 });
        let gives_way = |d: &Dialing| !self.goes_on(d, peer);
        if on && self.dialing.borrow().get(peer).is_some_and(gives_way) {
            let d = self.dialing.borrow_mut().remove(peer).expect("a dial");
            if let Some(conn) = &d.conn {
                conn.close(0u32.into(), CLOSED_BUSY);
            }
            d.abort.abort();
        }
        let _ = self.serving.call2(&JsValue::NULL, &peer.into(), &on.into());
    }

    /// The page's dial to `peer`, when it goes on: the peer's is refused as
    /// given way.
    fn carries(&self, peer: &str) -> bool {
        let dialing = self.dialing.borrow();
        dialing.get(peer).is_some_and(|d| self.goes_on(d, peer))
    }

    fn carrying(&self, peer: &str, on: bool) {
        self.peer.replace(Some(peer.into()));
        if let Some(d) = self.dialing.borrow_mut().get_mut(peer) {
            d.carried |= on;
        }
        let _ = self
            .serving
            .call3(&JsValue::NULL, &peer.into(), &on.into(), &JsValue::TRUE);
    }

    fn reached(&self, conn: &Connection, kept: bool) {
        let peer = conn.remote_id().to_string();
        if let Some(d) = self.dialing.borrow_mut().get_mut(&peer) {
            d.reached = true;
            d.conn = (!kept).then(|| conn.clone());
        }
    }

    fn tried(&self, addr: &EndpointAddr, label: Option<&str>, e: &anyhow::Error) {
        let addr = serde_json::to_string(addr).unwrap_or_default();
        let _ = self.tried.call4(
            &JsValue::NULL,
            &addr.into(),
            &label.into(),
            &format!("{e:#}").into(),
            &is_busy(e).into(),
        );
    }

    fn preparing(&self, n: usize, _signed: usize) {
        let (_, got, applied, of) = self.at.get();
        self.at.set(match n {
            1 => (1, 0, 0, 0),
            _ => (n, got, applied, of),
        });
    }

    fn got(&self, n: usize) {
        let (round, _, applied, of) = self.at.get();
        self.at.set((round, n, applied, of));
    }

    fn progress(&self, done: usize, of: usize) {
        let (round, got, _, _) = self.at.get();
        self.at.set((round, got, done, of));
        let _ = self
            .progress
            .call2(&JsValue::NULL, &(done as u32).into(), &(of as u32).into());
    }

    async fn verify(&self, peer: &str, sums: bool) -> Result<String> {
        let mut argv = vec!["sync", "pipe", "verify", "--peer", peer];
        if !sums {
            argv.push("--ordered");
        }
        Ok(self.run(&argv, None).await?.trim().to_string())
    }

    async fn digest(&self, peer: &str) -> Result<(String, Digest)> {
        let argv = ["sync", "pipe", "digest", "--peer", peer];
        Ok(serde_json::from_str(&self.run(&argv, None).await?)?)
    }

    async fn held(&self, peer: &str, hids: &[String]) -> Result<Vec<serde_json::Value>> {
        let argv = ["sync", "pipe", "held", "--peer", peer];
        let hids = serde_json::to_string(hids)?;
        Ok(serde_json::from_str(&self.run(&argv, Some(&hids)).await?)?)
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
        let (holds, schema) = (holds.to_string(), version.schema.to_string());
        let floor = version.floor.map(|f| f.to_string());
        let mut argv = vec!["sync", "handshake", peer, "--label", label, "--addr", &addr];
        argv.extend(["--holds", &holds]);
        if version.schema > 0 {
            argv.extend(["--datum", &version.datum, "--schema", &schema]);
        }
        if let Some(floor) = &floor {
            argv.extend(["--floor", floor]);
        }
        if let Some(secret) = invite {
            argv.extend(["--invite", secret]);
        }
        if let Some(chain) = chain {
            argv.push("--chain");
            argv.push(chain);
        }
        if dialed {
            argv.push("--dialed");
        }
        let records = records.map(|r| r.join("\n"));
        if records.is_some() {
            argv.push("--records");
        }
        Ok(self.run(&argv, records.as_deref()).await?.trim() == "added")
    }

    async fn records(&self) -> Result<Vec<String>> {
        let out = self.run(&["sync", "pipe", "records"], None).await?;
        Ok(out.lines().map(String::from).collect())
    }

    async fn hold(&self, records: &[String]) -> Result<()> {
        self.run(&["sync", "pipe", "hold"], Some(&records.join("\n")))
            .await?;
        Ok(())
    }

    fn version(&self) -> Version {
        self.version.clone()
    }

    async fn mark_gave_way(&self) -> Result<()> {
        self.run(&["sync", "pending-join", "--gave-way"], None)
            .await?;
        Ok(())
    }

    async fn marked_gave_way(&self) -> Result<bool> {
        let held = self.run(&["sync", "pending-join"], None).await?;
        let j: serde_json::Value = serde_json::from_str(held.trim())?;
        Ok(j["gave_way"].as_bool().unwrap_or(false))
    }

    async fn holds(&self) -> Result<u64> {
        Ok(self.run(&["sync", "holds"], None).await?.trim().parse()?)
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
        let vector = vector.map(serde_json::to_string).transpose()?;
        let error = error.map(|e| format!("{e:#}"));
        let said = serde_json::to_string(met)?;
        let words = serde_json::to_string(presence)?;
        let mut argv = vec!["sync", "record-session", peer];
        if !met.is_empty() {
            argv.extend(["--met", &said]);
        }
        if !presence.is_empty() {
            argv.extend(["--presence", &words]);
        }
        if let Some(v) = &vector {
            argv.extend(["--vector", v]);
        }
        if let Some(m) = verify {
            argv.extend(["--verify", if m { "match" } else { "mismatch" }]);
        }
        if let Some(e) = &error {
            argv.extend(["--error", e]);
        }
        if offline {
            argv.push("--offline");
        }
        self.run(&argv, None).await.map(drop)
    }

    /// The native store's `known`, not `sync status`, the dearest read a
    /// session made (da-tvv4j).
    /// A line naming a `presence` is a member's word of when it reached
    /// the chain; any other, an address.
    async fn known(&self) -> Result<(Vec<EndpointAddr>, Vec<String>)> {
        let out = self.run(&["sync", "pipe", "known"], None).await?;
        let (words, addrs): (Vec<&str>, _) = out.lines().partition(|l| crate::is_presence(l));
        Ok((
            addrs
                .iter()
                .filter_map(|l| serde_json::from_str(l).ok())
                .collect(),
            words.into_iter().map(str::to_owned).collect(),
        ))
    }
}

/// One database's endpoint, and the CLI that is its store.
#[wasm_bindgen]
pub struct Node {
    ep: Endpoint,
    cli: Cli,
}

/// A session arriving, not yet served ([`accept`]).
#[wasm_bindgen]
pub struct Pending(Arriving);

fn report(rep: Result<Report>) -> Result<String, JsError> {
    serde_json::to_string(&rep.map_err(|e| js(format!("{e:#}")))?).map_err(js)
}

/// Whether a session failed only as a copy was busy.
fn is_busy(e: &anyhow::Error) -> bool {
    failure(e) == Some(Failure::Refused(Why::Busy))
}

/// [`report`], its error with `busy` set where a copy was only busy.
fn report_busy(rep: Result<Report>) -> Result<String, JsValue> {
    let busy = rep.as_ref().err().is_some_and(is_busy);
    report(rep).map_err(|e| {
        let e = JsValue::from(e);
        let _ = Reflect::set(&e, &"busy".into(), &busy.into());
        e
    })
}

/// What a ticket or join link says of itself ([`About`], as JSON): what a
/// page asks before it redeems one (da-l9kdr). Never the secret. `relay`
/// says whether the inviter's address names its relay: one that does not,
/// made before the page reached it, no other device reaches (da-y9voq).
#[wasm_bindgen]
pub fn about(ticket: String) -> Result<String, JsError> {
    let ticket = Ticket::decode(&ticket).map_err(js)?;
    let mut about = serde_json::to_value(&ticket.about).map_err(js)?;
    let relay = ticket
        .addrs
        .first()
        .is_some_and(|a| a.relay_urls().next().is_some());
    about["relay"] = relay.into();
    serde_json::to_string(&about).map_err(js)
}

/// Sign a waiting `datum sync login` in (da-mzqs4): send `message`, the
/// account sealed to its device key, to the CLI `link` names, from an
/// endpoint of its own under `key` (hex, fresh), on n0's relays or `relay`.
/// Its refusal is the error.
#[wasm_bindgen]
pub async fn login(
    link: String,
    key: String,
    relay: Option<String>,
    message: String,
) -> Result<(), JsError> {
    let to = Login::decode(&link).map_err(js)?;
    let ep = bind_dialer(secret_of(&key)?, &relay.map_or(Net::N0, Net::Relay))
        .await
        .map_err(js)?;
    let sent = login_send(&ep, &to, message.as_bytes()).await;
    ep.close().await;
    sent.map_err(|e| js(format!("{e:#}")))
}

/// 32 bytes of hex: a key.
fn secret_of(key: &str) -> Result<[u8; 32], JsError> {
    let bytes: Vec<u8> = (0..key.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(key.get(i..i + 2).unwrap_or("zz"), 16))
        .collect::<Result<_, _>>()
        .map_err(js)?;
    bytes.try_into().map_err(|_| js("not an endpoint key"))
}

#[wasm_bindgen]
impl Node {
    /// Bind the endpoint whose key is `key` (hex, `datum sync
    /// endpoint-key`), on n0's relays or the one `relay` names. `datum`
    /// `schema` and `floor` are what the CLI runs (`sync status --json`'s
    /// `this`).
    /// `idle` is `DATUM_SYNC_TIMEOUT_S` for a page's tests, every node's.
    #[allow(clippy::too_many_arguments)]
    pub async fn bind(
        key: String,
        relay: Option<String>,
        idle: Option<u32>,
        label: String,
        datum: String,
        schema: u32,
        floor: u32,
        run: Function,
        progress: Function,
        serving: Function,
        tried: Function,
    ) -> Result<Node, JsError> {
        let secret = secret_of(&key)?;
        IDLE_S.store(idle.unwrap_or(0).into(), Relaxed);
        let net = relay.map_or(Net::N0, Net::Relay);
        let ep = bind(secret, &net).await.map_err(js)?;
        Ok(Node {
            cli: Cli {
                run,
                progress,
                serving,
                tried,
                id: ep.id().to_string(),
                label: Rc::new(label.into()),
                version: Version {
                    datum,
                    schema,
                    floor: Some(floor),
                },
                open: Rc::default(),
                joining: Rc::default(),
                dialing: Rc::default(),
                peer: RefCell::default(),
                at: Cell::default(),
            },
            ep,
        })
    }

    pub fn id(&self) -> String {
        self.ep.id().to_string()
    }

    /// Why this endpoint holds no connection to its relay now, in words, or
    /// `undefined` while it holds one: the sync grid's dot for this device
    /// (da-aw109), and what the Sync pane says beside «not connected»
    /// (da_r50fo0he).
    pub fn unrelayed(&self) -> Option<String> {
        let all = self.ep.home_relay_status().get();
        if all.iter().any(|s| s.is_connected()) {
            return None;
        }
        let failed = all
            .iter()
            .find_map(|s| s.last_error().map(|e| format!("{}: {e:#}", s.url())));
        Some(failed.unwrap_or_else(|| match all.first() {
            Some(s) => format!("connecting to {}", s.url()),
            None => "no relay reached yet".into(),
        }))
    }

    /// The relay it holds a connection to, if it holds one.
    pub fn relay(&self) -> Option<String> {
        let all = self.ep.home_relay_status().get();
        all.iter()
            .find(|s| s.is_connected())
            .map(|s| s.url().to_string())
    }

    /// Where a peer reaches this endpoint, as the JSON `sync_peers` keeps.
    pub fn addr(&self) -> Result<String, JsError> {
        serde_json::to_string(&self.ep.addr()).map_err(js)
    }

    /// The next session arriving, on a new connection or one kept
    /// (da-3jcth); `undefined` once the endpoint closed.
    pub async fn accept(&self) -> Option<Pending> {
        accept(&self.ep).await.map(Pending)
    }

    /// Serve `pending`; its report, as JSON. A session refused as busy
    /// fails with `busy` set on its error: no failure (da_immyclv1). An
    /// error's `peer` is who dialed, where it connected: sessions served
    /// overlap, so the page can't tell from `serving` (da_ecdf3nw4).
    pub async fn serve(&self, pending: Pending) -> Result<String, JsValue> {
        let mut peer = None;
        let cli = self.session();
        report_busy(serve(&cli, &self.ep, pending.0, &mut peer).await).inspect_err(|e| {
            let _ = Reflect::set(e, &"peer".into(), &peer.into());
        })
    }

    /// Sync with the peer at `addr` (the JSON `sync_peers` keeps); the
    /// report, as JSON. A session the peer dialed before this one is past its
    /// handshake ends it ([`Dialing`]), and it fails as busy.
    /// `asked`, a person waiting (the first sync after a load, one asked
    /// for): the member is reached in [`Asked`]'s few seconds from its turn,
    /// as `datum sync`'s, not in the idle limit (da-612uv). One refused as
    /// busy, or given way, fails with `busy` set, as [`Node::serve`]'s.
    pub async fn dial(&self, addr: String, asked: bool) -> Result<String, JsValue> {
        let addr: EndpointAddr = serde_json::from_str(&addr).map_err(js)?;
        let peer = addr.id.to_string();
        let turn = self.turn(false).await;
        let asked = asked.then(Asked::now);
        let (abort, registration) = AbortHandle::new_pair();
        let dialing = Dialing {
            carried: false,
            reached: false,
            conn: None,
            abort,
            _turn: turn,
        };
        self.cli.dialing.borrow_mut().insert(peer.clone(), dialing);
        let cli = self.session();
        let dialed = dial(&cli, &self.ep, addr, None, asked.as_ref());
        let Ok(rep) = Abortable::new(dialed, registration).await else {
            return report_busy(Err(closed_carried(short(&peer))));
        };
        self.cli.dialing.borrow_mut().remove(&peer);
        report_busy(rep)
    }

    /// The store of one session: this page's, with a place of its own.
    fn session(&self) -> Cli {
        Cli {
            peer: RefCell::default(),
            at: Cell::default(),
            ..self.cli.clone()
        }
    }

    /// `datum sync chain join [--label]`: keep `ticket` as this database's
    /// pending join, as `label`, which the admit records, and try it once
    /// for a few seconds an address (da-4qpwf). Admitted, it syncs and its
    /// report says so; kept ([`join_kept`]), the report is `{"pending": true,
    /// "label": <the inviter's>, "said": <what a member answered>}`
    /// and the leader redeems it later ([`Node::redeem_pending`]). A copy
    /// that may not join is refused before anything is kept, and a member's
    /// refusal ends the join with its words.
    pub async fn connect(&self, ticket: String, label: Option<String>) -> Result<String, JsError> {
        let t = Ticket::decode(&ticket).map_err(js)?;
        let about = serde_json::to_string(&t.about).map_err(js)?;
        let mut hold = vec!["sync", "pending-join", "--hold", &ticket, "--about", &about];
        if let Some(label) = &label {
            hold.extend(["--label", label]);
            self.cli.label.replace(label.clone());
        }
        let held = Cell::new(false);
        let rep = self.redeeming(&t, true, Some((&hold, &held))).await;
        match rep {
            // Kept while a retry may change it, with what a member answered.
            Err(e) if join_kept(&t, &e) => Ok(serde_json::json!({
                "pending": true, "label": t.about.from, "said": answered(&e),
            })
            .to_string()),
            Err(e) => {
                // A join refused before it was kept leaves an older one alone.
                let lost = matches!(e.downcast_ref::<Lost>(), Some(Lost(r, _)) if r.redeemed);
                if held.get() && !lost {
                    let _ = self
                        .cli
                        .run(&["sync", "pending-join", "--clear"], None)
                        .await;
                }
                report(Err(e))
            }
            rep => {
                // A plain dial's handshake carries no invite, which ends it.
                let _ = self
                    .cli
                    .run(&["sync", "pending-join", "--clear"], None)
                    .await;
                report(rep)
            }
        }
    }

    /// Redeem this database's pending join, if it holds one a member has not
    /// refused for good, as it was asked to join (da-4qpwf): `null` with none.
    /// A refusal no retry changes is kept on the join, and ends its retries.
    #[wasm_bindgen(js_name = redeemPending)]
    pub async fn redeem_pending(&self) -> Result<String, JsError> {
        let held = self
            .cli
            .run(&["sync", "pending-join"], None)
            .await
            .map_err(js)?;
        let j: serde_json::Value = serde_json::from_str(held.trim()).map_err(js)?;
        let Some(ticket) = j["ticket"].as_str().filter(|_| j["refused"].is_null()) else {
            return Ok("null".into());
        };
        let t = Ticket::decode(ticket).map_err(js)?;
        if let Some(label) = j["label"].as_str() {
            self.cli.label.replace(label.into());
        }
        let rep = self.redeeming(&t, false, None).await;
        if rep.is_ok() {
            let _ = self
                .cli
                .run(&["sync", "pending-join", "--clear"], None)
                .await;
        }
        if let Err(e) = &rep {
            let lost = matches!(e.downcast_ref::<Lost>(), Some(Lost(r, _)) if r.redeemed);
            if !lost && !retries(&t, e) {
                let why = format!("{e:#}");
                let _ = self
                    .cli
                    .run(&["sync", "pending-join", "--refused", &why], None)
                    .await;
            }
        }
        report(rep)
    }

    /// Redeem `t`, `asked` with a person waiting. One refused as busy gives
    /// up its turn and tries again, for [`JOIN_WAITS`] (da-tqg19): two pages
    /// each holding a turn refuse each other's session, and a member's sync
    /// met in passing is no reason a join fails. The wait is jittered, so two
    /// pages that met do not meet again in step. A background redeem
    /// (`!asked`) gives up at the first: the next pull tries again.
    ///
    /// `keep`, a person's join: in its first turn, before it dials, whether
    /// this copy may join, and then the CLI line keeping it, `true` once
    /// kept. The join holds its turn from its first process, as it did
    /// before it was kept (da-tqg19): a session served meanwhile is the one
    /// refused, never the join.
    async fn redeeming(
        &self,
        t: &Ticket,
        asked: bool,
        mut keep: Option<(&[&str], &Cell<bool>)>,
    ) -> Result<Report> {
        let began = n0_future::time::Instant::now();
        loop {
            let rep = {
                let _turn = self.turn(true).await;
                if let Some((hold, held)) = keep.take() {
                    may_redeem(&self.cli, t).await?;
                    self.cli.run(hold, None).await?;
                    held.set(true);
                }
                redeem(&self.session(), &self.ep, t, asked).await
            };
            let busy = rep.as_ref().err().is_some_and(is_busy);
            if !busy || !asked || began.elapsed() > JOIN_WAITS {
                return rep;
            }
            let ms = 250.0 + 750.0 * js_sys::Math::random();
            n0_future::time::sleep(Duration::from_millis(ms as u64)).await;
        }
    }

    /// Open a session once no join runs, or a `join` once no session is open:
    /// a dial waits its turn before it reaches the peer, so the peer waits on
    /// nothing ([`Cli::applying`]).
    async fn turn(&self, join: bool) -> Turn {
        let Cli { open, joining, .. } = &self.cli;
        while joining.get() || (join && open.get() > 0) {
            n0_future::time::sleep(Duration::from_millis(100)).await;
        }
        open.set(open.get() + 1);
        joining.set(join);
        Turn {
            open: open.clone(),
            join: join.then(|| joining.clone()),
        }
    }

    /// The ticket for an invite whose secret is `secret` — this endpoint's
    /// address, then `also`'s (a JSON list of addresses, a chain's members),
    /// and `about` (JSON, [`About`]). This address names the relay once the
    /// endpoint has reached it, which [`bind`] waits only 10 s for and a
    /// loaded machine can miss: a bare address, which no redeemer reaches
    /// without discovery (da-kfhty).
    pub async fn ticket(
        &self,
        secret: String,
        also: Option<String>,
        about: Option<String>,
    ) -> Result<String, JsError> {
        let _ = timeout(Duration::from_secs(30), self.ep.online()).await;
        let mut addrs = vec![self.ep.addr()];
        if let Some(also) = also {
            addrs.extend(serde_json::from_str::<Vec<EndpointAddr>>(&also).map_err(js)?);
        }
        let about = about
            .map(|a| serde_json::from_str(&a))
            .transpose()
            .map_err(js)?
            .unwrap_or_default();
        Ticket {
            addrs,
            secret,
            about,
        }
        .encode()
        .map_err(js)
    }

    pub async fn close(&self) {
        self.ep.close().await;
    }
}
