//! The sync vault joins Easy Sync (docs/sync-vault.md §1.6, da-zi3ix): a side
//! channel shaped like a peer, not a session. No handshake and no verify: a
//! pull applies what the folder holds through the apply a session's ops go
//! through (`Db::sync_apply`, under the same `<db>.applying` gate), which
//! judges each op by its own signer, never by the channel; a push sends what
//! the folder lacks, as far as the last pull read it. The vault moves ops
//! between copies and changes no fold rule, so the next p2p session between
//! two members verifies as today.
//!
//! Natively bare `datum sync`, `sync run` and the daemon call [`exchange_kept`]
//! after the p2p sessions, over the store this copy kept (`Db::vault_store`):
//! Dropbox's and S3's by `curl`, or a directory ([`super::LocalStore`],
//! `{"store": "local", "path"}`). Each exchange relists the folder: a change
//! feed between ticks (Dropbox's `list_folder/longpoll`) would go in
//! `sync_vault::beside`'s wait, and is not built.
//!
//! datum.day's leader does the HTTP and hands the CLI what it got ([`Given`]):
//! [`apply_given`] answers the names it still wants, or pulls; [`push_given`]
//! answers the bundles to put. So the format is this crate's alone.
//!
//! The names key, `N(x)`'s, is the chain's (da-jwhg0): a `vault_names` record
//! seals it to every holder with the store the vault is pinned to, as a
//! `vault_grant` seals it the person's grant to that store (da_7qwl86wl), so a
//! device joins the vault by joining the chain ([`names_key`]). A full
//! member's first connect, or first exchange, makes it; any other copy waits
//! for one, and an agent the chain has sealed none yet reads its door
//! ([`door`], docs/sync-vault.md §1.7). The kept grant keeps a copy as `names_key`, which datum.day's
//! leader reads, and a grant pasted with one other than the chain's is
//! refused.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use anyhow::{anyhow, bail, ensure, Result};
use data_encoding::{BASE64, HEXLOWER};
use datum_core::db::chain::{
    account_doors, ed25519_admin_key, names_commit, NamesHeld, VaultSecret, ACCOUNT,
};
use datum_core::db::Db;
use datum_parse::time::{rfc3339::millis_text, system_timestamp, TimestampExt};
use serde_json::{json, Value};

use super::bundle::{listed, Pulled, Pushed, Vault, Wait, LIMITS};
use super::{VaultError, VaultStore};

/// What one exchange did.
#[derive(Debug, Default)]
pub struct Exchanged {
    pulled: Pulled,
    pushed: Pushed,
    /// What it waits on, in words: a key, a member's admit.
    pub waits: Vec<String>,
    /// Whether it admitted this copy by its account (§1.8): its pages of
    /// devices are signed again then, to list it (da_q2f4gdiq).
    pub admitted: bool,
    /// Each vault whose exchange failed while another's ran, and why.
    pub failed: Vec<String>,
}

impl Exchanged {
    /// `other`, another vault's exchange, added to this one.
    #[cfg(feature = "net")]
    fn absorb(&mut self, other: Exchanged) {
        let (p, q) = (&mut self.pulled, other.pulled);
        p.opened += q.opened;
        p.applied.add(q.applied);
        p.refused.extend(q.refused);
        p.waits.extend(q.waits);
        p.across.extend(q.across);
        let (p, q) = (&mut self.pushed, other.pushed);
        p.put.extend(q.put);
        p.said.extend(q.said);
        p.waits.extend(q.waits);
        for w in other.waits {
            if !self.waits.contains(&w) {
                self.waits.push(w);
            }
        }
        self.admitted |= other.admitted;
    }

    /// Whether it opened or put any bundle.
    pub fn moved(&self) -> bool {
        self.pulled.opened > 0 || !self.pushed.put.is_empty()
    }

    /// One line: what it read and wrote, and what it waits on; then one for
    /// each writer across a sync floor, what it was told.
    pub fn line(&self) -> String {
        let s = &self.pulled.applied.summary;
        let mut line = format!(
            "the vault: {} bundle(s) read, {} change(s) applied; {} bundle(s) put",
            self.pulled.opened,
            s.applied,
            self.pushed.put.len()
        );
        if !self.waits.is_empty() {
            line.push_str(&format!("; waits for {}", self.waits.join(", ")));
        }
        for why in &self.pulled.across {
            line.push_str(&format!("\nthe vault: {why}"));
        }
        for why in &self.failed {
            line.push_str(&format!("\nthe vault in {why}"));
        }
        line
    }

    /// Every word a pull or push said, one a line.
    pub fn said(&self) -> impl Iterator<Item = &String> {
        let p = &self.pulled;
        (p.refused.iter())
            .chain(&p.applied.dropped)
            .chain(&p.applied.summary.refused)
            .chain(&self.pushed.said)
    }
}

/// The names key a grant carries, if it carries one: 64 hex characters,
/// either case. Anything else is refused, never replaced: two copies meet in
/// the folder only by holding the same key, so a mangled one would read
/// nothing of the others and say nothing (vremya, #2391).
pub fn grant_names_key(grant: &Value) -> Result<Option<[u8; 32]>> {
    let held = match &grant["names_key"] {
        Value::Null => return Ok(None),
        Value::String(s) => s.to_ascii_lowercase(),
        other => bail!("the vault's names_key is {other}, not 64 hex characters"),
    };
    if let Some((i, c)) = held.char_indices().find(|(_, c)| !c.is_ascii_hexdigit()) {
        bail!(
            "the vault's names_key holds «{c}» at character {}: it is 64 hex characters",
            i + 1
        );
    }
    let key = HEXLOWER
        .decode(held.as_bytes())
        .ok()
        .and_then(|k| k.try_into().ok());
    key.map(Some).ok_or_else(|| {
        anyhow!(
            "the vault's names_key is {} hex characters: it is 64 (32 bytes)",
            held.len()
        )
    })
}

/// A grant's names key, refused unless it reads, and kept lowercase.
pub fn check_names_key(grant: &mut Value) -> Result<()> {
    if let Some(key) = grant_names_key(grant)? {
        grant["names_key"] = HEXLOWER.encode(&key).into();
    }
    Ok(())
}

/// How a copy reaches its chain's folder: by its names key, or not yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Names {
    Key([u8; 32]),
    /// What it waits on, in words.
    Waits(&'static str),
}

/// A grant whose names key is not its chain's.
const NOT_THE_CHAINS: &str =
    "the names key this grant carries is not the one this chain's vault uses: \
     refused, never kept. Connect this device's own grant, with no names key: the chain carries it";

/// The store `kept` reaches, as the chain pins it (§3.3): Dropbox's account,
/// an S3 store's endpoint, bucket and prefix, a directory's path.
pub fn store_identity(kept: &Value) -> Value {
    datum_core::db::vault_identity(kept)
}

/// A store's identity in words.
fn named(id: &Value) -> String {
    let s = |k: &str| id[k].as_str().unwrap_or_default();
    match s("store") {
        "dropbox" => format!("the Dropbox account {}", s("account_id")),
        "onedrive" => format!("the OneDrive {}", s("account_id")),
        "s3" => {
            let under = match s("prefix") {
                "" => String::new(),
                p => format!(" under {p}"),
            };
            format!("the S3 bucket {} at {}{under}", s("bucket"), s("endpoint"))
        }
        _ => format!("the directory {}", s("path")),
    }
}

/// Notes what `names` leaves the vault waiting on, as an exchange would:
/// a pin approved is no wait any more (da_0p5824qz).
pub fn note_names(db: &Db, names: Names) -> Result<()> {
    let mut v = db.vault_noted()?.unwrap_or_else(|| json!({}));
    v["waits"] = match names {
        Names::Key(_) => json!([]),
        Names::Waits(w) => json!([w]),
    };
    Ok(db.vault_note(&v)?)
}

/// What a copy the chain has sealed no names key to yet waits on.
const SEAL: &str = "a member to seal it the vault's names key";

/// What a locked chain's vault waits on before its pin is set.
pub const APPROVAL: &str =
    "an admin to approve the vault's pin (`datum sync vault connect` on a full member asks)";

/// The records setting a locked chain's vault pin for `kept`, unsigned, for
/// an admin to sign before they are written: none where the chain is open,
/// has its pin, or this copy is no full member. Keeps the names key in `kept`.
pub fn pin_records(db: &Db, kept: &mut Value) -> Result<Option<Vec<Value>>> {
    let chain = db.sync_chain()?;
    if !chain.exists() || chain.is_open() || !chain.vault_member(&db.sync_endpoint_id()?) {
        return Ok(None);
    }
    // A further vault's (da_o0iyrnwl), its own key: never another's.
    let key = match db.vault_names_key(&store_identity(kept))? {
        NamesHeld::None => grant_names_key(kept)?.unwrap_or_else(rand::random),
        NamesHeld::Elsewhere(stores) if chain.vault_names_vaults().len() <= stores.len() => {
            rand::random()
        }
        _ => return Ok(None),
    };
    kept["names_key"] = HEXLOWER.encode(&key).into();
    Ok(Some(db.vault_names_records(&key, &store_identity(kept))?))
}

/// A grant handed in, `keep`'s, refused where it carries a names key other
/// than the chain's: never kept (da-jwhg0).
pub fn check_chains_key(db: &Db, grant: &Value) -> Result<()> {
    let chain = db.sync_chain()?;
    let vaults = chain.vault_names_vaults();
    if let (Some(k), false) = (grant_names_key(grant)?, vaults.is_empty()) {
        ensure!(
            vaults.iter().any(|(commit, _)| names_commit(&k) == *commit),
            NOT_THE_CHAINS
        );
    }
    Ok(())
}

/// The names key `kept` reaches its chain's folder by, kept in it: the one
/// the chain seals this copy, once its store is the one the chain pins;
/// where the chain has none, one this copy, a live full member, makes and
/// writes (the grant's own, if it carries one). A grant naming another store
/// is refused in words naming both. A key kept, pasted or its own, is
/// replaced by the chain's, and waits for it where none is sealed to it yet:
/// only the seal says the store the chain pins (canary, on #2426).
pub fn names_key(db: &Db, kept: &mut Value) -> Result<Names> {
    let held = grant_names_key(kept)?;
    let chain = db.sync_chain()?;
    if !chain.exists() {
        return Ok(held.map_or(Names::Waits("a sync chain"), Names::Key));
    }
    let ours = store_identity(kept);
    let member = chain.vault_member(&db.sync_endpoint_id()?);
    let key = match db.vault_names_key(&ours)? {
        NamesHeld::Opened(n) => {
            db.vault_names_seal_new_holders()?;
            db.vault_grant_share(kept)?;
            n.key
        }
        // A vault of the chain not sealed to this copy yet may be this
        // store's: it waits for that seal rather than add one beside it.
        NamesHeld::Elsewhere(stores) if chain.vault_names_vaults().len() > stores.len() => {
            return Ok(Names::Waits(SEAL))
        }
        // Another store than every vault's: a full member adds it as one
        // more vault (da_o0iyrnwl), any other copy is refused.
        NamesHeld::Elsewhere(stores) if !member => {
            let theirs: Vec<String> = stores.iter().map(named).collect();
            bail!(
                "{} is not a store this chain's vaults are in, {}: this grant is refused. Connect a grant to one of them, or have a full member add it",
                named(&ours),
                theirs.join(", ")
            )
        }
        NamesHeld::Elsewhere(_) if !chain.is_open() => return Ok(Names::Waits(APPROVAL)),
        NamesHeld::Elsewhere(_) => {
            let key: [u8; 32] = rand::random();
            db.vault_names_write(&key, &ours)?;
            kept["names_key"] = HEXLOWER.encode(&key).into();
            return names_key(db, kept);
        }
        // Its seal is what says the store it pins: a key held without it,
        // pasted or its own, reaches the folder with no store checked.
        NamesHeld::Sealed(_) => return Ok(Names::Waits(SEAL)),
        NamesHeld::None if !member => {
            return Ok(Names::Waits("a full member to connect the vault"))
        }
        // A locked chain's pin is an admin's act: `connect` asks for it.
        NamesHeld::None if !chain.is_open() => return Ok(Names::Waits(APPROVAL)),
        NamesHeld::None => {
            let key = held.unwrap_or_else(rand::random);
            db.vault_names_write(&key, &store_identity(kept))?;
            // Read back, so this copy remembers the pin it set.
            kept["names_key"] = HEXLOWER.encode(&key).into();
            return names_key(db, kept);
        }
    };
    kept["names_key"] = HEXLOWER.encode(&key).into();
    Ok(Names::Key(key))
}

/// What `connect` says of the names key: nothing where the chain carries it,
/// else what the vault waits for. Why is `datum help sync`'s.
pub fn joined(names: Names) -> String {
    match names {
        Names::Key(_) => String::new(),
        Names::Waits(w) => format!("waits for {w}"),
    }
}

/// The store `kept` names, in a word or two: `Dropbox`, `S3 bucket <B>`.
/// No account id: Dropbox's is an opaque one, never shown.
pub fn store_word(kept: &Value) -> String {
    match kept["store"].as_str() {
        Some("dropbox") => "Dropbox".into(),
        Some("onedrive") => "OneDrive".into(),
        Some("s3") => format!("S3 bucket {}", kept["bucket"].as_str().unwrap_or_default()),
        other => other.unwrap_or("a store").into(),
    }
}

/// `connect`'s one line: `Vault connected: Dropbox`, and what it waits for.
pub fn connected(kept: &Value, names: Names) -> String {
    match joined(names) {
        w if w.is_empty() => format!("Vault connected: {}", store_word(kept)),
        w => format!("Vault connected: {}, {w}", store_word(kept)),
    }
}

#[test]
fn connect_says_one_line_and_no_account() {
    let dropbox = json!({"store": "dropbox", "account_id": "dbid:x"});
    assert_eq!(
        connected(&dropbox, Names::Key([0; 32])),
        "Vault connected: Dropbox"
    );
    let s3 = json!({"store": "s3", "bucket": "b"});
    assert_eq!(
        connected(&s3, Names::Waits("a sync chain")),
        "Vault connected: S3 bucket b, waits for a sync chain"
    );
}

/// Why `store`'s folder is not this chain's vault, if it is not: the chain
/// holds key records of its vault, and the folder none of them.
pub fn folder_check<S: VaultStore + ?Sized>(
    db: &Db,
    store: &S,
    names: [u8; 32],
) -> Result<Option<String>> {
    match vault(db, store, names)? {
        Some(v) => v.foreign(db),
        None => Ok(None),
    }
}

/// Each folder of this chain's vault in `store` that a key said to be
/// read-only is tried in ([`Vault::probed`]).
#[cfg(feature = "net")]
pub fn probed(db: &Db, store: &super::S3Store, names: [u8; 32]) -> Result<Vec<String>> {
    let audiences = db.sync_chain()?.vault_audiences();
    let v = vault(db, store, names)?.ok_or_else(|| anyhow!("no sync chain"))?;
    Ok(v.probed(&db.sync_endpoint_id()?, &audiences))
}

/// An exchange that waits on `w` before it reads or writes, noted.
pub fn waiting(db: &Db, w: &str) -> Result<Exchanged> {
    let x = Exchanged {
        waits: vec![w.to_string()],
        ..Default::default()
    };
    note(db, Some(&x), None, None, false)?;
    Ok(x)
}

/// The chain's folder in `store`, as this copy reads it, if it is in one
/// or joining one.
fn vault<'a, S: VaultStore + ?Sized>(
    db: &Db,
    store: &'a S,
    names: [u8; 32],
) -> Result<Option<Vault<'a, S>>> {
    let cleared = (db.vault_stores()?.iter())
        .flat_map(|k| k["cleared"].as_array().cloned().unwrap_or_default())
        .filter_map(|n| n.as_str().map(String::from))
        .collect();
    Ok(chain_of(db)?.map(|chain| Vault {
        store,
        names,
        chain,
        limits: LIMITS,
        doors: BTreeMap::new(),
        sign: None,
        cleared,
    }))
}

/// The id of the chain this copy holds, else of the one its pending join
/// names.
fn chain_of(db: &Db) -> Result<Option<String>> {
    let chain = db.sync_chain()?;
    if chain.exists() {
        return Ok(Some(chain.id));
    }
    Ok(db.sync_join_pending()?.and_then(|j| j.chain))
}

/// Pull, then push, through `store`, and keep what it did for `sync status`.
/// A pull that fails still pushes: this copy's own writes reach the vault
/// whatever the store refused it, and the pull's error is the exchange's.
pub fn exchange<S: VaultStore + ?Sized>(
    db: &Db,
    store: &S,
    names: [u8; 32],
) -> Result<Option<Exchanged>> {
    exchange_through(db, store, names, BTreeMap::new(), None)
}

/// [`exchange`], reading too with the epochs' secrets `doors` opened, and
/// admitting this copy by the account key `sign` as the pull brings a chain
/// that lists it as an admin, before the data and the push (§1.8).
fn exchange_through<S: VaultStore + ?Sized>(
    db: &Db,
    store: &S,
    names: [u8; 32],
    doors: BTreeMap<String, VaultSecret>,
    sign: Option<&[u8; 32]>,
) -> Result<Option<Exchanged>> {
    let Some(mut v) = vault(db, store, names)? else {
        return Ok(None);
    };
    v.doors = doors;
    v.sign = sign.copied();
    let began = stamp();
    let done = (|| {
        let pulled = v.pull(db);
        // Kept before the push, whose expiry revoke reads it.
        if pulled.is_ok() {
            let mut noted = db.vault_noted()?.unwrap_or_else(|| json!({}));
            noted["pulled"] = began.as_str().into();
            db.vault_note(&noted)?;
        }
        let pushed = v.push(db);
        let (pulled, pushed) = (pulled?, pushed?);
        Ok(Exchanged {
            admitted: pulled.admitted,
            waits: waits(db, &pulled, &pushed)?,
            pulled,
            pushed,
            ..Default::default()
        })
    })();
    note(
        db,
        done.as_ref().ok(),
        done.as_ref().err(),
        Some(&began),
        true,
    )?;
    done.map(Some)
}

/// Said while the folder names a key record this copy has not (§2.3).
const HIDDEN: &str = "a key record its folder names and this copy has not, as when a device was expelled, or someone hides \
    that it was. Until it has it, this copy writes nothing to the vault: sync once with your other devices online. If \
    that does not end it, disconnect the vault for every device and connect it again";

/// Said in its place where a connect would clear none of them.
const PLANTED: &str = "more key records its folder names and this copy has not than any expel leaves: someone with the \
    vault's token planted them. This copy writes nothing to the vault, and connecting it again does not clear them. \
    Disconnect it for every device, empty its keys folder at the provider, the deleted files there too, then connect it";

/// What an exchange waits on: a key not here yet, a member's admit.
fn waits(db: &Db, pulled: &Pulled, pushed: &Pushed) -> Result<Vec<String>> {
    let chain = db.sync_chain()?;
    let me = db.sync_endpoint_id()?;
    let live = chain
        .member(&me)
        .is_some_and(|m| m.revoked.is_none() && m.purged.is_none() && m.left.is_none());
    let mut waits = Vec::new();
    if !live {
        waits.push("a member to admit this copy".to_string());
    }
    for w in pulled.waits.union(&pushed.waits) {
        waits.push(match w {
            Wait::Key => "a member to seal it a key".into(),
            Wait::Hidden => HIDDEN.into(),
            Wait::Planted => PLANTED.into(),
            Wait::Build => "an upgrade of datum, to read a newer bundle".into(),
            Wait::Behind(writer) => format!(
                "{}'s upgrade of datum, below this copy's sync floor",
                member_named(&chain, writer)
            ),
        });
    }
    Ok(waits)
}

/// Whether `e` is a grant's end.
fn grant_ended(e: &anyhow::Error) -> bool {
    (e.chain()).any(|c| matches!(c.downcast_ref::<VaultError>(), Some(VaultError::Revoked)))
}

/// A member by its label, with its id where another member shares it; an
/// endpoint the chain does not hold by its id.
fn member_named(chain: &datum_core::db::chain::Chain, endpoint: &str) -> String {
    let id = &endpoint[..endpoint.len().min(10)];
    let Some(m) = chain.member(endpoint) else {
        return id.to_string();
    };
    let shared = (chain.members.iter()).any(|o| o.endpoint != endpoint && o.label == m.label);
    match shared {
        true => format!("{} ({id})", m.label),
        false => m.label.clone(),
    }
}

/// Keep what an exchange did, or why it failed, keeping when it last
/// pulled and pushed.
fn note(
    db: &Db,
    done: Option<&Exchanged>,
    failed: Option<&anyhow::Error>,
    pulled: Option<&str>,
    pushed: bool,
) -> Result<()> {
    let mut v = db.vault_noted()?.unwrap_or_else(|| json!({}));
    match (done, failed) {
        (Some(x), _) => {
            if let Some(began) = pulled {
                v["pulled"] = began.into();
            }
            if pushed {
                v["pushed"] = stamp().into();
            }
            v["waits"] = json!(x.waits);
            v["error"] = Value::Null;
        }
        (None, Some(e)) => v["error"] = format!("{e:#}").into(),
        (None, None) => return Ok(()),
    }
    db.vault_note(&v)?;
    // Said to the chain when it changes (da_oi2rlnh0): a store that answered
    // means the grant works, and only a grant ended means it does not, so a
    // network that comes and goes writes nothing. One that only waits (a
    // passkey, a pin) pulled and pushed nothing, so says nothing either.
    // The first vault's alone (da_o0iyrnwl): the device list says one grant,
    // and two vaults that disagree would rewrite it each exchange.
    if !FIRST.get() {
        return Ok(());
    }
    match (done, failed) {
        (Some(_), _) if pulled.is_some() || pushed => db.vault_works(Some(true)),
        (None, Some(e)) if grant_ended(e) => db.vault_works(Some(false)),
        _ => {}
    }
    Ok(())
}

thread_local! {
    /// Whether the exchange running is the first grant's (da_o0iyrnwl): until
    /// the device list has a row a vault (da_8azu5xa5), the first alone says
    /// whether its grant works.
    static FIRST: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// [`FIRST`] set while it lives, and true again once it drops, unwinding too.
struct First;

impl First {
    #[cfg_attr(not(feature = "net"), allow(dead_code))]
    fn is(first: bool) -> First {
        FIRST.set(first);
        First
    }
}

impl Drop for First {
    fn drop(&mut self) {
        FIRST.set(true);
    }
}

/// datum.day's exchange failed on the page's side, `why`: noted as a native
/// one's failure is, until an exchange is done (da_qq995hf3).
pub fn failed(db: &Db, why: &str) -> Result<()> {
    note(db, None, Some(&anyhow!("{why}")), None, false)
}

/// Now, as `vault_last` keeps it. A pull is kept as the time it began, so an
/// expiry's revoke never names less than what was pushed before it (da_lxjorzhv).
fn stamp() -> String {
    millis_text(system_timestamp().timestamp_millis())
}

/// The lock a session's apply takes, so a pull's apply takes its turn. None
/// where a session's takes none either: a database in memory, or a filesystem
/// with no locks; and none on datum.day, whose CLI runs one process at a time.
#[cfg(feature = "net")]
pub(crate) fn gate(db: &Db) -> Option<std::fs::File> {
    let path = crate::net::apply_gate(db)?;
    let f = std::fs::File::options()
        .create(true)
        .append(true)
        .open(path)
        .ok()?;
    f.lock().ok().map(|()| f)
}

#[cfg(not(feature = "net"))]
pub(crate) fn gate(_: &Db) -> Option<()> {
    None
}

/// The store `kept` names: Dropbox's or OneDrive's app folder, an S3 bucket or a directory.
#[cfg(feature = "net")]
pub fn store_of(kept: &Value) -> Result<Box<dyn VaultStore>> {
    use super::{dropbox, onedrive, s3, DropboxStore, LocalStore, OneDriveStore, S3Store};
    Ok(match kept["store"].as_str() {
        Some("dropbox") => {
            let grant = dropbox::Grant::from_json(kept)
                .ok_or_else(|| anyhow!("the Dropbox grant kept is unreadable"))?;
            Box::new(DropboxStore::new(grant, dropbox::Hosts::from_env()?))
        }
        Some("onedrive") => {
            let grant = onedrive::Grant::from_json(kept)
                .ok_or_else(|| anyhow!("the OneDrive grant kept is unreadable"))?;
            Box::new(OneDriveStore::new(grant, onedrive::Hosts::from_env()?))
        }
        Some("s3") => Box::new(S3Store::new(
            s3::Grant::from_json(kept).map_err(anyhow::Error::msg)?,
        )),
        Some("local") => {
            let path = kept["path"]
                .as_str()
                .ok_or_else(|| anyhow!("a local vault names no path"))?;
            Box::new(LocalStore::new(path)?)
        }
        other => anyhow::bail!(
            "the vault kept is {}, which this datum does not reach",
            other.unwrap_or("no store")
        ),
    })
}

/// [`exchange`] through each store this copy kept, one vault after another
/// (da_o0iyrnwl): none where it keeps none, is in no chain and joining none,
/// or is paused. `sign`, the account key's secret from a passkey's PRF
/// output, opens the account's door where the chain seals this copy no names
/// key (docs/sync-vault.md §1.8). A vault that fails is said, and the others
/// exchange still: it fails only when every one failed, with the first's
/// error. A restore reads every vault it reaches, so any one answering is
/// enough, and two never disagree: each op is judged by its signer, and
/// what one lacks the other's brings.
#[cfg(feature = "net")]
pub fn exchange_kept(db: &Db, sign: Option<&[u8; 32]>) -> Result<Option<Exchanged>> {
    let (mut done, mut first_err): (Option<Exchanged>, Option<anyhow::Error>) = (None, None);
    let mut failed = Vec::new();
    for (i, kept) in db.vault_stores()?.into_iter().enumerate() {
        let x = {
            let _first = First::is(i == 0);
            exchange_one(db, kept.clone(), sign)
        };
        match x {
            Ok(Some(x)) => match &mut done {
                Some(d) => d.absorb(x),
                None => done = Some(x),
            },
            Ok(None) => {}
            Err(e) => {
                failed.push(format!("{}: {e:#}", store_word(&kept)));
                first_err.get_or_insert(e);
            }
        }
    }
    match (done, first_err) {
        (Some(mut d), _) => {
            d.failed = failed;
            Ok(Some(d))
        }
        (None, Some(e)) => Err(e),
        (None, None) => Ok(None),
    }
}

/// [`exchange_kept`] through the one store `kept`.
#[cfg(feature = "net")]
fn exchange_one(db: &Db, mut kept: Value, sign: Option<&[u8; 32]>) -> Result<Option<Exchanged>> {
    // A restore in no chain yet reads its door by its code's members (§4.2).
    let anchors = match db.sync_chain()?.exists() {
        true => vec![],
        false => joining_through(db)?,
    };
    if db.sync_paused()?.is_some() || chain_of(db)?.is_none() {
        return Ok(None);
    }
    let store = store_of(&kept).inspect_err(|e| drop(note(db, None, Some(e), None, false)))?;
    let x = match reach(db, &mut kept, &*store, sign, &anchors) {
        Ok(Ok((names, doors))) => exchange_through(db, &*store, names, doors, sign),
        Ok(Err(w)) => waiting(db, w).map(Some),
        Err(e) => Err(e),
    };
    // A refresh that handed a new token (OneDrive's): kept on every way out,
    // waiting or failed too, so the grant lives on while it is used
    // (da_htl0gfxs): reaching the doors reads the store.
    if let Some(token) = store.renewed() {
        let id = store_identity(&kept);
        let all = db.vault_stores()?;
        if let Some(mut grant) = all.into_iter().find(|k| store_identity(k) == id) {
            grant["refresh_token"] = token.into();
            db.vault_store_keep(&grant)?;
        }
    }
    x
}

/// The names key and the epochs' secrets `kept`'s folder in `store` opens
/// to, or what it waits on: the chain's key, else this device's door (§1.7),
/// else the account's under `sign` (§1.8). Natively's and datum.day's alike
/// (da_qq995hf3). A changed `kept` is kept; a failure is noted.
pub fn reach<S: VaultStore + ?Sized>(
    db: &Db,
    kept: &mut Value,
    store: &S,
    sign: Option<&[u8; 32]>,
    anchors: &[String],
) -> Result<Result<([u8; 32], Doors), &'static str>> {
    let before = kept.clone();
    let reached = names_key(db, kept).and_then(|n| match n {
        // The account's doors too, where the PRF output is here: a device
        // its old passkey admitted reads the epoch made at a rotation (§1.8).
        Names::Key(k) => {
            let opened = sign.map(|s| account_door(db, store, kept, s)).transpose()?;
            Ok(Ok((
                k,
                opened.flatten().map(|(_, d)| d).unwrap_or_default(),
            )))
        }
        Names::Waits(w) => {
            let opened = match door(db, store, kept, anchors)? {
                Some(k) => Some((k, BTreeMap::new())),
                None => sign
                    .map(|s| account_door(db, store, kept, s))
                    .transpose()?
                    .flatten(),
            };
            Ok(match opened {
                Some(o) => Ok(o),
                None if sign.is_none() && account_reads(db)? => Err(PASSKEY),
                // A restore in no chain waits on its door, which only a full
                // member's push puts in the folder.
                None if !anchors.is_empty() => Err(DOOR),
                None => Err(w),
            })
        }
    });
    if let Err(e) = &reached {
        note(db, None, Some(e), None, false)?;
    }
    if *kept != before {
        db.vault_store_keep(kept)?;
    }
    reached
}

/// Whether this copy's account's door could open its vault, no member having
/// admitted it: joining a chain its account's record names a vault for
/// (da_buol0ko5), or holding one with a vault pinned that it is no member of,
/// as the door's, or that its passkey alone admitted it to.
fn account_reads(db: &Db) -> Result<bool> {
    let chain = db.sync_chain()?;
    Ok(match chain.exists() {
        true => {
            let me = db.sync_endpoint_id()?;
            chain.vault_names_commit().is_some()
                && chain.member(&me).is_none_or(|m| m.via == ACCOUNT)
        }
        false => db.sync_join_pending()?.is_some_and(|j| j.vault.is_some()),
    })
}

/// The epochs' secrets account doors opened, by epoch: they read, and nothing more.
pub type Doors = BTreeMap<String, VaultSecret>;

/// What an agent's restore waits on while the folder holds no door for it.
const DOOR: &str =
    "a full member to push this agent's door to the vault (`datum sync` on one of its devices)";

/// What a copy joining by its account waits on before a member seals it a key:
/// datum.day asks the passkey on its word (`sync vault --json`'s `passkey`).
pub const PASSKEY: &str =
    "another device of the chain, or your passkey to read the vault before (`DATUM_ACCOUNT`)";

/// The names key and the `all` epochs' secrets the account doors in `store`
/// open to under the account key `sign` (docs/sync-vault.md §1.8): a device
/// signed in by passkey reads the vault before a member admits it. Refused
/// where the store a door names is not `kept`'s. Never kept: the chain
/// says them once a member admits this copy.
pub fn account_door<S: VaultStore + ?Sized>(
    db: &Db,
    store: &S,
    kept: &Value,
    sign: &[u8; 32],
) -> Result<Option<([u8; 32], Doors)>> {
    let Some(chain) = chain_of(db)? else {
        return Ok(None);
    };
    let at = account_doors(&ed25519_admin_key(sign));
    let ours = store_identity(kept);
    let (mut names, mut secrets) = (None, BTreeMap::new());
    for name in listed(store)?.iter().filter(|n| n.starts_with(&at)) {
        let bytes = match store.get(name) {
            Ok(b) => b,
            Err(VaultError::NotFound(_)) => continue,
            Err(e) => return Err(e.into()),
        };
        let Some(d) = db.vault_account_door_open(&bytes, sign, &chain)? else {
            continue;
        };
        ensure!(
            ours == d.store,
            "{} is not the store this chain's vault is in, {}: this grant is refused",
            named(&ours),
            named(&d.store)
        );
        // The names key never rotates: a door naming another is not read.
        if *names.get_or_insert(d.names) == d.names {
            secrets.insert(d.secret.0, d.secret.1);
        }
    }
    Ok(names.map(|n| (n, secrets)))
}

/// The endpoints the pending join's ticket names, the code's members: none
/// where it holds none.
#[cfg(feature = "net")]
fn joining_through(db: &Db) -> Result<Vec<String>> {
    let pending = db.sync_join_pending()?;
    let ticket = pending.and_then(|j| datum_sync_wire::Ticket::decode(&j.ticket).ok());
    let addrs = ticket.map(|t| t.addrs).unwrap_or_default();
    Ok(addrs
        .iter()
        .map(|a| HEXLOWER.encode(a.id.as_bytes()))
        .collect())
}

/// The names key a door of this copy's in `store` opens to (docs/sync-vault.md
/// §1.7, §1.8): an agent's or an account-admitted device's way to the folder
/// while the chain it holds has sealed it none,
/// refused where the store it names is not `kept`'s. Never kept: the next
/// pull brings the record itself, and from then on the chain says it.
/// `anchors`, the endpoints a copy in no chain trusts to have signed it.
pub fn door<S: VaultStore + ?Sized>(
    db: &Db,
    store: &S,
    kept: &Value,
    anchors: &[String],
) -> Result<Option<[u8; 32]>> {
    // A door refused (a device's from another chain) leaves the next to
    // try: its refusal is said only where none opens.
    let (mut opened, mut refused) = (None, None);
    for (name, secret) in db.vault_door_keys()? {
        let bytes = match store.get(&name) {
            Ok(b) => b,
            Err(VaultError::NotFound(_)) => continue,
            Err(e) => return Err(e.into()),
        };
        match db.vault_door_open(&bytes, anchors, &secret) {
            Ok(Some(n)) => {
                opened = Some(n);
                break;
            }
            Ok(None) => {}
            Err(e) => refused = Some(e),
        }
    }
    let Some(n) = opened else {
        return refused.map_or(Ok(None), |e| Err(e.into()));
    };
    let ours = store_identity(kept);
    ensure!(
        ours == n.store,
        "{} is not the store this chain's vault is in, {}: this grant is refused",
        named(&ours),
        named(&n.store)
    );
    Ok(Some(n.key))
}

/// A store as datum.day hands it over: the listing it read, the blobs it
/// got, and, as the CLI asks, the names it wants and the blobs to put.
pub struct Given {
    listing: Vec<String>,
    /// The names the store says were deleted, where it shows them.
    deleted: Option<Vec<String>>,
    got: BTreeMap<String, Vec<u8>>,
    wanted: RefCell<BTreeSet<String>>,
    put: RefCell<Vec<(String, Vec<u8>)>>,
}

impl Given {
    /// From `{"listing": [names], "deleted": [names], "got": {name: base64}}`,
    /// no `deleted` where the store shows none.
    pub fn read(v: &Value) -> Result<Given> {
        let listing = (v["listing"].as_array().into_iter().flatten())
            .map(|n| {
                n.as_str()
                    .map(String::from)
                    .ok_or_else(|| anyhow!("a name in the listing is no string"))
            })
            .collect::<Result<_>>()?;
        let mut got = BTreeMap::new();
        for (name, b) in v["got"].as_object().into_iter().flatten() {
            let b = b.as_str().ok_or_else(|| anyhow!("{name}: no base64"))?;
            got.insert(
                name.clone(),
                BASE64
                    .decode(b.as_bytes())
                    .map_err(|e| anyhow!("{name}: {e}"))?,
            );
        }
        Ok(Given {
            listing,
            deleted: serde_json::from_value(v["deleted"].clone())
                .map_err(|e| anyhow!("the names deleted: {e}"))?,
            got,
            wanted: RefCell::default(),
            put: RefCell::default(),
        })
    }

    /// The names a read asked for that the page has not got, taken.
    pub fn wanted(&self) -> BTreeSet<String> {
        self.wanted.take()
    }
}

impl VaultStore for Given {
    fn deleted(&self, _: &str) -> Result<Option<Vec<String>>, VaultError> {
        Ok(self.deleted.clone())
    }

    fn list(&self, _: Option<&str>) -> Result<(Vec<String>, Option<String>), VaultError> {
        Ok((self.listing.clone(), None))
    }

    fn get(&self, name: &str) -> Result<Vec<u8>, VaultError> {
        match self.got.get(name) {
            Some(b) => Ok(b.clone()),
            // Not listed, not there: a door never put (da_qq995hf3).
            None if !self.listing.iter().any(|n| n == name) => {
                Err(VaultError::NotFound(name.to_string()))
            }
            None => {
                self.wanted.borrow_mut().insert(name.to_string());
                Err(VaultError::NotFound(name.to_string()))
            }
        }
    }

    fn put_new(&self, name: &str, bytes: &[u8]) -> Result<(), VaultError> {
        let put = self.put.borrow().iter().any(|(n, _)| n == name);
        if put || self.listing.iter().any(|n| n == name) {
            return Err(VaultError::Exists(name.to_string()));
        }
        self.put
            .borrow_mut()
            .push((name.to_string(), bytes.to_vec()));
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), VaultError> {
        Err(VaultError::BadName(
            name.to_string(),
            "the page deletes nothing yet",
        ))
    }

    fn revoke(&self) -> Result<(), VaultError> {
        Err(VaultError::Revoked)
    }
}

/// datum.day's pull: `{"want": [names]}` while it lacks a blob the pull
/// reads, else the pull, and the names a later round of it wanted. `sign`, the
/// account key's secret, admits this copy as natively (§1.8), and `admitted`
/// says it did.
pub fn apply_given(
    db: &Db,
    given: &Given,
    (names, doors): ([u8; 32], Doors),
    sign: Option<&[u8; 32]>,
) -> Result<Value> {
    let Some(mut v) = vault(db, given, names)? else {
        return Ok(json!({"want": []}));
    };
    v.doors = doors;
    v.sign = sign.copied();
    let mut want: BTreeSet<String> = (v.wants(db)?.into_iter())
        .filter(|n| !given.got.contains_key(n))
        .collect();
    want.extend(given.wanted.take());
    if !want.is_empty() {
        return Ok(json!({"want": want}));
    }
    let began = stamp();
    let pulled = v.pull(db);
    let x = pulled.map(|pulled| Exchanged {
        pulled,
        ..Default::default()
    });
    note(db, x.as_ref().ok(), x.as_ref().err(), Some(&began), false)?;
    let x = x?;
    let said: Vec<&String> = x.said().collect();
    Ok(json!({
        "want": given.wanted.take(), "opened": x.pulled.opened,
        "applied": x.pulled.applied.summary.applied, "said": said, "waits": x.waits,
        "admitted": x.pulled.admitted,
    }))
}

/// datum.day's push: `{"put": [{"name", "bytes": base64}], "said"}`, each to
/// be put as named. Kept as put: one the page fails to put is gone from the
/// next listing, so the next pull forgets it and the next push sends it again.
pub fn push_given(db: &Db, given: &Given, (names, doors): ([u8; 32], Doors)) -> Result<Value> {
    let Some(mut v) = vault(db, given, names)? else {
        return Ok(json!({"put": [], "said": []}));
    };
    v.doors = doors;
    let pushed = v.push(db);
    let x = pushed.and_then(|pushed| {
        let none = Pulled::default();
        Ok(Exchanged {
            waits: waits(db, &none, &pushed)?,
            pulled: none,
            pushed,
            ..Default::default()
        })
    });
    note(db, x.as_ref().ok(), x.as_ref().err(), None, true)?;
    let x = x?;
    let put: Vec<Value> = (given.put.take().into_iter())
        .map(|(name, b)| json!({"name": name, "bytes": BASE64.encode(&b)}))
        .collect();
    Ok(json!({"put": put, "said": x.pushed.said, "waits": x.waits}))
}
