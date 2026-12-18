//! The account record (da-rnxp4): which chains a passkey's account is in,
//! and a member of each to dial, so a device newly signed in joins them. It
//! is a pkarr packet (BEP44, as a pkarr relay takes it, ours and n0's) under
//! the account key, one TXT record `_datum` holding the
//! list sealed with the account's encryption key: anyone may fetch it, only
//! the account's devices read it, and only its key writes it.
//!
//! A packet's DNS part is at most 1000 bytes, so the list is compact (a
//! chain's id, its database's name, members' endpoint ids, and the relay to
//! reach them by when it is not n0's), and over the limit each chain keeps
//! fewer members, down to one, the most recently seen: a joiner needs one
//! member online, and the chain's records give it the rest. Past one member
//! a chain it is refused, naming the most that fit.

use super::chain::{approve_records, approved, batch, record_digest, Admin, Role};
use super::{digest, hex, unhex};
use aes_gcm::aead::{Aead, KeyInit};
use ed25519_dalek::{Signer, SigningKey, Verifier, VerifyingKey};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// The account key's approval of what `link` carries, as a key file's would
/// be (da-k04lr): the record's [`sign_ed25519`], or a batch's digest signed.
pub fn approve_ed25519(link: &str, secret: &[u8; 32]) -> Option<String> {
    let records = approve_records(link)?;
    let d = match records.as_slice() {
        [one] => record_digest(one),
        all => digest(&batch(all)),
    };
    Some(hex(&SigningKey::from_bytes(secret).sign(&d).to_bytes()))
}

/// The signature of an approval `code` that `admins` take for every one of
/// `records` (each carrying its `batch`, if any): a code may hold several,
/// joined by `.`, as datum.day's does, its passkey asked once for both its
/// WebAuthn assertion and the account key's (da-k04lr). None taken, the
/// first, for the chain to refuse in its own words.
pub fn pick_approval<'a>(admins: &[Admin], records: &[Value], code: &'a str) -> &'a str {
    let mut each = code.trim().split('.');
    let first = each.next().unwrap_or_default();
    std::iter::once(first)
        .chain(each)
        .find(|sig| {
            records.iter().all(|r| {
                let mut r = r.clone();
                r["sig"] = (*sig).into();
                approved(admins, &r, &record_digest(&r)).is_ok()
            })
        })
        .unwrap_or(first)
}

/// The admins a genesis names, to check an approval of it against.
pub fn genesis_admins(genesis: &Value) -> Vec<Admin> {
    let keys = genesis["admins"].as_array().into_iter().flatten();
    keys.filter_map(|a| a["key"].as_str())
        .map(|key| Admin {
            key: key.into(),
            label: String::new(),
            added: String::new(),
        })
        .collect()
}

/// What datum.day asks a passkey's WebAuthn PRF of, as `prf.eval.first`: the
/// same 32 bytes come back on every device the passkey is synced to, and
/// nothing else produces them. The two keys below are derived from them.
pub const ACCOUNT_PRF_SALT: &str = "datum.day account v1";

/// An account's two keys, by HKDF-SHA256 (RFC 5869, no salt) of the PRF
/// output with a fixed `info` each: `sign`, the Ed25519 secret of the
/// account key, an admin of every chain made signed in; `seal`, the key for
/// what only the account's own devices read. A device keeps `seal` and the
/// account key's public half alone, never the PRF output (da-k04lr): the
/// `info` strings differ, so `seal` gives nothing of `sign`, and every admin
/// act asks the passkey again.
pub struct AccountKeys {
    pub sign: [u8; 32],
    pub seal: [u8; 32],
}

/// HMAC-SHA-256 (RFC 2104): the HKDF below, the sync vault's S3 signing
/// (`datum-sync`'s `vault/s3.rs`) and its hidden names (`vault/bundle.rs`).
pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    match key.len() > 64 {
        true => k[..32].copy_from_slice(&Sha256::digest(key)),
        false => k[..key.len()].copy_from_slice(key),
    }
    let pad = |b: u8| k.map(|x| x ^ b);
    let inner = Sha256::new()
        .chain_update(pad(0x36))
        .chain_update(msg)
        .finalize();
    Sha256::new()
        .chain_update(pad(0x5c))
        .chain_update(inner)
        .finalize()
        .into()
}

/// HKDF-SHA256's first 32 bytes of output.
pub(super) fn hkdf32(salt: &[u8], ikm: &[u8], info: &[u8]) -> [u8; 32] {
    let prk = hmac_sha256(salt, ikm);
    hmac_sha256(&prk, &[info, &[1]].concat())
}

pub fn account_keys(prf: &[u8; 32]) -> AccountKeys {
    AccountKeys {
        sign: hkdf32(&[], prf, b"datum account key v1"),
        seal: hkdf32(&[], prf, b"datum account encryption key v1"),
    }
}

/// The TXT record's name, under the account key's zone.
const NAME: &str = "_datum";
/// A page of devices' TXT record's name, under its page key's zone: no
/// record of the account's (da_buol0ko5).
const PAGE: &str = "_devices";
/// BEP44's limit on a pkarr packet's DNS part.
const MAX_DNS: usize = 1000;
/// The members a chain lists while they fit.
const FEW: usize = 3;
const NONCE: usize = 12;
/// A pkarr relay's body, as iroh-dns's `SignedPacket::to_relay_payload`
/// has it: the signature, `..SIG`; the seq, `SIG..SEQ`, a u64 big-endian
/// (bencoded only in what the signature covers, `signable`); the DNS
/// packet, `SEQ..`.
const SIG: usize = 64;
const SEQ: usize = SIG + 8;

/// A body's seq.
fn seq(body: &[u8]) -> Option<u64> {
    Some(u64::from_be_bytes(body.get(SIG..SEQ)?.try_into().ok()?))
}

/// One of the account's chains, as the record lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub chain: String,
    pub db: String,
    /// Endpoint ids, hex, the most recently seen first.
    pub members: Vec<String>,
    /// Its sync vault's store, `dropbox`, `onedrive`, `s3` or `local`, where it has one
    /// (da_buol0ko5): so a device signing in offers this device's grant.
    pub vault: Option<String>,
    /// How many pages its device list takes (`publish_pages`), each under
    /// a key derived from the PRF and the chain ([`page_key`]).
    pub pages: u8,
}

/// One device of a chain, as its pages list it (da_buol0ko5): its endpoint
/// id, or an agent's standing device key, hex; its label; and `member`,
/// `reader`, `writer` or `agent`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Device {
    pub id: String,
    pub label: String,
    pub kind: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    /// The relay its members are reached by, when not n0's.
    pub relay: Option<String>,
    pub chains: Vec<Listed>,
}

/// z-base-32, pkarr's spelling of a key in a name and a relay's URL.
pub fn z32(key: &[u8; 32]) -> String {
    let mut spec = data_encoding::Specification::new();
    spec.symbols.push_str("ybndrfg8ejkmcpqxot1uwisza345h769");
    spec.encoding().expect("z-base-32").encode(key)
}

/// The account key's public half.
pub fn public(sign: &[u8; 32]) -> [u8; 32] {
    SigningKey::from_bytes(sign).verifying_key().to_bytes()
}

/// The account key, as pkarr names it.
pub fn name(sign: &[u8; 32]) -> String {
    z32(&public(sign))
}

fn put(out: &mut Vec<u8>, s: &[u8]) {
    out.push(s.len().min(255) as u8);
    out.extend_from_slice(&s[..s.len().min(255)]);
}

fn encode(r: &Record) -> Vec<u8> {
    let mut out = vec![2];
    put(&mut out, r.relay.as_deref().unwrap_or("").as_bytes());
    for c in &r.chains {
        put(&mut out, c.chain.as_bytes());
        put(&mut out, c.db.as_bytes());
        let members: Vec<[u8; 32]> = c.members.iter().filter_map(|m| unhex(m)).collect();
        out.push(members.len() as u8);
        members.iter().for_each(|m| out.extend_from_slice(m));
        put(&mut out, c.vault.as_deref().unwrap_or("").as_bytes());
        out.push(c.pages);
    }
    out
}

fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (head, rest) = (b.get(..n)?, b.get(n..)?);
    *b = rest;
    Some(head)
}

fn text(b: &mut &[u8]) -> Option<String> {
    let n = take(b, 1)?[0] as usize;
    String::from_utf8(take(b, n)?.to_vec()).ok()
}

/// Version 1, before da_buol0ko5, holds no vault and no pages.
fn decode(mut b: &[u8]) -> Option<Record> {
    let v = take(&mut b, 1)?[0];
    (v == 1 || v == 2).then_some(())?;
    let relay = Some(text(&mut b)?).filter(|r| !r.is_empty());
    let mut chains = Vec::new();
    while !b.is_empty() {
        let (chain, db) = (text(&mut b)?, text(&mut b)?);
        let n = take(&mut b, 1)?[0] as usize;
        let members = (0..n)
            .map(|_| take(&mut b, 32).map(hex))
            .collect::<Option<_>>()?;
        let (vault, pages) = match v {
            1 => (None, 0),
            _ => (
                Some(text(&mut b)?).filter(|v| !v.is_empty()),
                take(&mut b, 1)?[0],
            ),
        };
        chains.push(Listed {
            chain,
            db,
            members,
            vault,
            pages,
        });
    }
    Some(Record { relay, chains })
}

/// The DNS packet: one answer, `_datum.<zone>` TXT, `text` in strings of
/// 255 bytes at most, a TTL of two hours.
fn packet(name: &str, zone: &str, text: &str) -> Vec<u8> {
    let mut p = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
    for label in [name, zone] {
        put(&mut p, label.as_bytes());
    }
    p.push(0);
    p.extend_from_slice(&[0, 16, 0, 1, 0, 0, 0x1c, 0x20]);
    let chunks: Vec<&[u8]> = text.as_bytes().chunks(255).collect();
    let rdlen = chunks.iter().map(|c| c.len() + 1).sum::<usize>() as u16;
    p.extend_from_slice(&rdlen.to_be_bytes());
    chunks.iter().for_each(|c| put(&mut p, c));
    p
}

/// What BEP44 signs of a packet.
fn signable(micros: u64, packet: &[u8]) -> Vec<u8> {
    let mut s = format!("3:seqi{micros}e1:v{}:", packet.len()).into_bytes();
    s.extend_from_slice(packet);
    s
}

/// The record as a pkarr relay's body, `sig ‖ time ‖ packet`, hex, signed
/// by `sign` and sealed with `seal`, at `micros`; each chain trimmed to as
/// few members as make it fit.
pub fn publish(
    r: &Record,
    sign: &[u8; 32],
    seal: &[u8; 32],
    micros: u64,
) -> Result<String, String> {
    // What the encoding cannot hold is refused, never cut or dropped.
    let texts = r
        .chains
        .iter()
        .flat_map(|c| [&c.chain, &c.db])
        .chain(&r.relay);
    if let Some(t) = texts.into_iter().find(|t| t.len() > 255) {
        return Err(format!(
            "{t:?} is longer than an account record holds (255 bytes)"
        ));
    }
    let members = r.chains.iter().flat_map(|c| &c.members);
    if let Some(m) = members.into_iter().find(|m| unhex::<32>(m).is_none()) {
        return Err(format!("{m:?} is no endpoint id"));
    }
    let fits = |r: &Record| {
        (1..=FEW).rev().find_map(|few| {
            let mut trimmed = r.clone();
            trimmed
                .chains
                .iter_mut()
                .for_each(|c| c.members.truncate(few));
            sealed_packet(NAME, sign, seal, &encode(&trimmed))
        })
    };
    if let Some(p) = fits(r) {
        return Ok(signed(sign, micros, &p));
    }
    // The longest run of the chains that fits, each at one member.
    let most = (1..r.chains.len()).rev().find(|&n| {
        fits(&Record {
            relay: r.relay.clone(),
            chains: r.chains[..n].to_vec(),
        })
        .is_some()
    });
    Err(match most {
        Some(most) => format!(
            "the account is in {} sync chains, and its record holds at most {most}: a pkarr packet is 1000 bytes",
            r.chains.len()
        ),
        None => "not one of the account's sync chains fits its record: a pkarr packet is 1000 bytes".into(),
    })
}

/// The record a relay's `body` (hex) holds, if the account `public` signed
/// it and `seal` opens it.
pub fn open(body: &str, public: &[u8; 32], seal: &[u8; 32]) -> Option<Record> {
    decode(&unseal(body, public, seal)?)
}

/// `plain` sealed with `seal` in the DNS packet under `sign`'s zone, where
/// it fits a pkarr packet. A nonce is the same size whichever, so each try
/// seals with its own.
fn sealed_packet(name: &str, sign: &[u8; 32], seal: &[u8; 32], plain: &[u8]) -> Option<Vec<u8>> {
    let zone = z32(&public(sign));
    let nonce: [u8; NONCE] = rand::random();
    let sealed = aes_gcm::Aes256Gcm::new(seal.into())
        .encrypt(&nonce.into(), plain)
        .ok()?;
    let text = data_encoding::BASE64URL_NOPAD.encode(&[&nonce[..], &sealed].concat());
    Some(packet(name, &zone, &text)).filter(|p| p.len() <= MAX_DNS)
}

/// The relay's body, hex, of packet `p` signed by `sign` at `micros`.
fn signed(sign: &[u8; 32], micros: u64, p: &[u8]) -> String {
    let sig = SigningKey::from_bytes(sign)
        .sign(&signable(micros, p))
        .to_bytes();
    hex(&[&sig[..], &micros.to_be_bytes(), p].concat())
}

/// What a relay body (hex) seals, where `public` signed it and `seal` opens it.
fn unseal(body: &str, public: &[u8; 32], seal: &[u8; 32]) -> Option<Vec<u8>> {
    let body = &data_encoding::HEXLOWER_PERMISSIVE
        .decode(body.as_bytes())
        .ok()?;
    verified(body, public)?;
    let p = body.get(SEQ..)?;
    // Our own packet's one answer: skip the header and the name, then the
    // type, class, TTL and length, to its strings.
    let mut at = 12;
    while *p.get(at)? != 0 {
        at += 1 + *p.get(at)? as usize;
    }
    let rdata = p.get(at + 11..)?;
    let (mut text, mut i) = (Vec::new(), 0);
    while i < rdata.len() {
        let n = rdata[i] as usize;
        text.extend_from_slice(rdata.get(i + 1..i + 1 + n)?);
        i += 1 + n;
    }
    let bytes = data_encoding::BASE64URL_NOPAD.decode(&text).ok()?;
    let (nonce, sealed) = (bytes.get(..NONCE)?, bytes.get(NONCE..)?);
    aes_gcm::Aes256Gcm::new(seal.into())
        .decrypt(nonce.into(), sealed)
        .ok()
}

/// The signing key of page `n` of `chain`'s device list (da_buol0ko5): from
/// the PRF output, so only a passkey's answer writes or finds it, and a
/// device that keeps `seal` alone neither.
pub fn page_key(prf: &[u8; 32], chain: &str, n: u8) -> [u8; 32] {
    hkdf32(
        &[],
        prf,
        format!("datum account devices {chain} {n}").as_bytes(),
    )
}

const KINDS: [(&str, u8); 4] = [
    ("member", b'm'),
    ("reader", b'r'),
    ("writer", b'w'),
    ("agent", b'a'),
];

fn encode_page(chain: &str, n: u8, devices: &[Device]) -> Vec<u8> {
    let mut out = vec![b'p'];
    put(&mut out, chain.as_bytes());
    out.push(n);
    for d in devices {
        let kind = KINDS
            .iter()
            .find(|(k, _)| *k == d.kind)
            .map_or(b'm', |k| k.1);
        out.push(kind);
        out.extend_from_slice(&unhex::<32>(&d.id).unwrap_or_default());
        put(&mut out, d.label.as_bytes());
    }
    out
}

/// `chain`'s devices as pages, each a relay body (hex) under its page key
/// with that key's pkarr name, signed at `micros`: as many devices a page as
/// fit its 1000 bytes, in order, at most 255 pages. None for no device.
pub fn publish_pages(
    prf: &[u8; 32],
    seal: &[u8; 32],
    chain: &str,
    devices: &[Device],
    micros: u64,
) -> Result<Vec<(String, String)>, String> {
    if let Some(d) = devices.iter().find(|d| unhex::<32>(&d.id).is_none()) {
        return Err(format!("{:?} is no device id", d.id));
    }
    let (mut pages, mut rest) = (Vec::new(), devices);
    while !rest.is_empty() {
        let n = u8::try_from(pages.len()).map_err(|_| "more devices than 255 pages hold")?;
        let key = page_key(prf, chain, n);
        // The most of the rest that fit, at least one.
        let (p, took) = (1..=rest.len())
            .rev()
            .find_map(|i| {
                Some((
                    sealed_packet(PAGE, &key, seal, &encode_page(chain, n, &rest[..i]))?,
                    i,
                ))
            })
            .ok_or_else(|| format!("{:?} does not fit a page", rest[0].label))?;
        pages.push((z32(&public(&key)), signed(&key, micros, &p)));
        rest = &rest[took..];
    }
    Ok(pages)
}

/// The devices page `n` of `chain` lists, where `body` (hex) is that page:
/// signed by its page key and sealed with `seal`.
pub fn open_page(
    body: &str,
    prf: &[u8; 32],
    seal: &[u8; 32],
    chain: &str,
    n: u8,
) -> Option<Vec<Device>> {
    let plain = unseal(body, &public(&page_key(prf, chain, n)), seal)?;
    let mut b = plain.as_slice();
    (take(&mut b, 1)? == b"p").then_some(())?;
    (text(&mut b)? == chain && take(&mut b, 1)?[0] == n).then_some(())?;
    let mut devices = Vec::new();
    while !b.is_empty() {
        let kind = take(&mut b, 1)?[0];
        let kind = KINDS.iter().find(|k| k.1 == kind)?.0;
        let id = hex(take(&mut b, 32)?);
        devices.push(Device {
            id,
            label: text(&mut b)?,
            kind: kind.into(),
        });
    }
    Some(devices)
}

/// A relay body's seq, where `public` signed it as BEP44 has it and its
/// packet is within the 1000 bytes: what a pkarr relay takes.
pub fn verified(body: &[u8], public: &[u8; 32]) -> Option<u64> {
    let sig = ed25519_dalek::Signature::from_slice(body.get(..SIG)?).ok()?;
    let (micros, p) = (seq(body)?, body.get(SEQ..)?);
    // BEP44's limit on the packet, as a relay holds it.
    (p.len() <= MAX_DNS).then_some(())?;
    VerifyingKey::from_bytes(public)
        .ok()?
        .verify(&signable(micros, p), &sig)
        .ok()?;
    Some(micros)
}

/// datum's own pkarr relay (da-7rvvleun, iroh-dns-server), which keeps a
/// record a year past its signing (vividn, 2026-12-09: «cap it to a year»).
pub const DATUM_PKARR: &str = "https://pkarr.datum.day/pkarr";
/// n0's pkarr relay (iroh's `N0_DNS_PKARR_RELAY_PROD`).
pub const N0_PKARR: &str = "https://dns.iroh.link/pkarr";
/// How long datum's relay keeps a record past its signing.
pub const YEAR_SECS: u64 = 365 * 86_400;
/// How long n0's does (iroh-dns-server's eviction, measured in da-6vmak),
/// and any relay a list names with no days.
pub const WEEK_SECS: u64 = 7 * 86_400;

/// A pkarr relay the account record goes to, and how long it keeps one
/// past its signing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PkarrRelay {
    pub url: String,
    pub kept_secs: u64,
}

impl PkarrRelay {
    /// The record's URL on it, under the account key `public`.
    pub fn url_of(&self, public: &[u8; 32]) -> String {
        format!("{}/{}", self.url.trim_end_matches('/'), z32(public))
    }
}

/// The relays a list names, in reading order: comma-separated, each `URL`
/// or `URL#<days>`, the days it keeps a record (7 where unsaid, as n0's).
pub fn pkarr_relays_of(list: &str) -> Vec<PkarrRelay> {
    let each = list.split(',').map(str::trim).filter(|r| !r.is_empty());
    each.map(|r| match r.split_once('#') {
        Some((url, days)) => PkarrRelay {
            url: url.into(),
            kept_secs: days
                .parse::<u64>()
                .map_or(WEEK_SECS, |d| d.saturating_mul(86_400)),
        },
        None => PkarrRelay {
            url: r.into(),
            kept_secs: WEEK_SECS,
        },
    })
    .collect()
}

/// The relays the account record is published to and read from, ours then
/// n0's (da-7rvvleun): `DATUM_SYNC_PKARR`'s list where set.
pub fn pkarr_relays() -> Vec<PkarrRelay> {
    let list = std::env::var("DATUM_SYNC_PKARR")
        .unwrap_or_else(|_| format!("{DATUM_PKARR}#365,{N0_PKARR}"));
    pkarr_relays_of(&list)
}

/// The sequence number a publish signs: `now`, or past the record it read
/// (`held`, hex) where that is ahead, since a relay refuses a packet whose
/// number is lower than the one it holds, and a device's clock may trail
/// the last publisher's.
pub fn stamp(now: u64, held: Option<&str>) -> u64 {
    let held = held.and_then(|h| data_encoding::HEXLOWER_PERMISSIVE.decode(h.as_bytes()).ok());
    held.and_then(|b| seq(&b)).map_or(now, |s| now.max(s + 1))
}

/// `mine`, then the chains of `held` it lacks: a device publishes what it
/// holds itself and what the record held, so a device that has not joined
/// yet drops nothing, and its own members win.
pub fn union(mine: Record, held: Option<Record>) -> Record {
    let mut out = mine;
    for c in held.map(|h| h.chains).unwrap_or_default() {
        if out.chains.iter().all(|m| m.chain != c.chain) {
            out.chains.push(c);
        }
    }
    out
}

impl crate::db::Db {
    /// This copy's chain as the account record lists it, under the name
    /// `db`, when `key` (`ed25519:<hex>`) is one of its admins: this copy
    /// first, then each other live full member, the most recently seen first.
    pub fn sync_account_listed(&self, key: &str, db: &str) -> crate::error::Result<Option<Listed>> {
        let chain = self.sync_chain_served()?;
        if !chain.exists() || chain.admins.iter().all(|a| a.key != key) {
            return Ok(None);
        }
        let mut peers = self.sync_peers()?;
        peers.sort_by(|a, b| b.last_seen.cmp(&a.last_seen));
        let seen = |e: &str| peers.iter().position(|p| p.id == e).unwrap_or(usize::MAX);
        let me = self.sync_endpoint_id()?;
        let mut members: Vec<String> = chain
            .members
            .iter()
            .filter(|m| m.revoked.is_none() && m.purged.is_none() && m.left.is_none())
            // A joiner sends its full member's secret to each listed member in turn, and a
            // reader or a writer admits no one, so it is no address to send it to (da-omsdk).
            .filter(|m| m.role() == Role::Member)
            .filter(|m| m.endpoint != me)
            .map(|m| m.endpoint.clone())
            .collect();
        members.sort_by_key(|e| seen(e));
        members.insert(0, me);
        let vault = self.vault_store()?;
        let vault = vault
            .as_ref()
            .and_then(|v| v["store"].as_str())
            .map(String::from);
        Ok(Some(Listed {
            chain: chain.id,
            db: db.to_string(),
            members,
            vault,
            pages: 0,
        }))
    }

    /// This copy's chain's devices, as its pages list them (da_buol0ko5):
    /// each live member that is no agent's copy, then each agent's standing
    /// not revoked, by its device key, never an agent's copies; then each of
    /// `held`, the pages the relays held, that this copy's chain knows
    /// nothing of (da_q2f4gdiq): a device admitted where this copy has not
    /// heard yet, which another device's renewal must not drop. One the
    /// chain holds as gone stays gone.
    pub fn sync_account_devices(&self, held: &[Device]) -> crate::error::Result<Vec<Device>> {
        let chain = self.sync_chain_served()?;
        let live = chain
            .members
            .iter()
            .filter(|m| m.revoked.is_none() && m.purged.is_none() && m.left.is_none())
            .filter(|m| chain.agent(&m.endpoint).is_none())
            .map(|m| Device {
                id: m.endpoint.clone(),
                label: m.label.clone(),
                kind: match m.role() {
                    Role::Member => "member",
                    Role::Reader => "reader",
                    Role::Writer => "writer",
                }
                .into(),
            });
        let agents = chain
            .standings
            .iter()
            .filter(|(_, st)| st.revoked.is_none())
            .map(|(device, st)| Device {
                id: device.clone(),
                label: st.label.clone(),
                kind: "agent".into(),
            });
        let mut out: Vec<Device> = live.chain(agents).collect();
        let known = |id: &str| {
            chain.members.iter().any(|m| m.endpoint == id)
                || chain.standings.contains_key(id)
                || out.iter().any(|d| d.id == id)
        };
        let unheard: Vec<Device> = held.iter().filter(|d| !known(&d.id)).cloned().collect();
        out.extend(unheard);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_762_800_000_000_000;

    fn keys(n: u8) -> crate::db::sync::chain::AccountKeys {
        crate::db::sync::chain::account_keys(&[n; 32])
    }

    /// `n` chains, each with `members` members, as an account's databases name them.
    fn chains(n: usize, members: usize) -> Record {
        let chain = |i: usize| Listed {
            chain: format!("01kb{i:022}"),
            db: format!("datum{i}"),
            members: (0..members)
                .map(|m| hex(&[(i * 8 + m) as u8; 32]))
                .collect(),
            vault: Some("dropbox".into()),
            pages: 1,
        };
        Record {
            relay: None,
            chains: (0..n).map(chain).collect(),
        }
    }

    /// Published by one device and opened by another of the account; a
    /// stranger's keys read nothing of it, nor does a byte changed.
    #[test]
    fn the_account_reads_its_record_and_no_one_else_does() {
        let (a, b) = (keys(7), keys(8));
        let mut r = chains(2, 2);
        r.relay = Some("http://127.0.0.1:3340/".into());
        let body = publish(&r, &a.sign, &a.seal, NOW).unwrap();
        assert_eq!(open(&body, &public(&a.sign), &a.seal), Some(r.clone()));
        let bytes = data_encoding::HEXLOWER.decode(body.as_bytes()).unwrap();
        assert_eq!(seq(&bytes), Some(NOW));
        // The seq is the one the signature covers: another opens nothing.
        let mut reseq = bytes.clone();
        reseq[SIG..SEQ].copy_from_slice(&(NOW + 1).to_be_bytes());
        assert_eq!(open(&hex(&reseq), &public(&a.sign), &a.seal), None);
        // Another account: its key did not sign it, and its seal opens nothing.
        assert_eq!(open(&body, &public(&b.sign), &b.seal), None);
        assert_eq!(open(&body, &public(&a.sign), &b.seal), None);
        let mut forged = bytes.clone();
        *forged.last_mut().unwrap() ^= 1;
        assert_eq!(open(&hex(&forged), &public(&a.sign), &a.seal), None);
        // The name a relay keys it by is pkarr's: z-base-32 of the public key.
        assert_eq!(name(&a.sign).len(), 52);
        assert_eq!(z32(&[0; 32]), "y".repeat(52));
        assert_eq!(
            pkarr_relays_of("http://a/pkarr#365, http://b/pkarr"),
            [
                PkarrRelay {
                    url: "http://a/pkarr".into(),
                    kept_secs: YEAR_SECS
                },
                PkarrRelay {
                    url: "http://b/pkarr".into(),
                    kept_secs: WEEK_SECS
                }
            ]
        );
    }

    /// The most chains a record holds: each trimmed to its most recently
    /// seen member, every chain kept; one more is refused, naming the most.
    #[test]
    fn over_the_limit_members_go_before_chains_and_past_one_each_it_is_refused() {
        let a = keys(7);
        let most = (1..64)
            .take_while(|&n| publish(&chains(n, 3), &a.sign, &a.seal, NOW).is_ok())
            .last()
            .unwrap();
        assert!(most >= 8, "{most}");
        let body = publish(&chains(most, 3), &a.sign, &a.seal, NOW).unwrap();
        assert!(body.len() <= 2 * (SEQ + MAX_DNS));
        let read = open(&body, &public(&a.sign), &a.seal).unwrap();
        assert_eq!(read.chains.len(), most);
        for (got, all) in read.chains.iter().zip(chains(most, 3).chains) {
            assert_eq!(got.members, all.members[..1]);
        }
        // A few chains keep a few members.
        let few = open(
            &publish(&chains(2, 3), &a.sign, &a.seal, NOW).unwrap(),
            &public(&a.sign),
            &a.seal,
        );
        assert_eq!(few.unwrap().chains[0].members.len(), 3);
        let past = publish(&chains(most + 1, 3), &a.sign, &a.seal, NOW).unwrap_err();
        assert!(
            past.contains(&format!("in {} sync chains", most + 1)),
            "{past}"
        );
        assert!(past.contains(&format!("at most {most}")), "{past}");
    }

    /// A name too long for its byte of length, or a member that is no
    /// endpoint id, is refused: never stored cut or dropped.
    #[test]
    fn what_the_record_cannot_hold_is_refused() {
        let a = keys(7);
        let mut long = chains(1, 1);
        long.relay = Some(format!("https://{}/", "r".repeat(250)));
        assert!(publish(&long, &a.sign, &a.seal, NOW)
            .unwrap_err()
            .contains("255 bytes"));
        let mut bad = chains(1, 1);
        bad.chains[0].members.push("zz".into());
        assert!(publish(&bad, &a.sign, &a.seal, NOW)
            .unwrap_err()
            .contains("no endpoint id"));
        let mut huge = chains(1, 1);
        huge.chains[0].db = "d".repeat(255);
        huge.chains[0].chain = "c".repeat(255);
        huge.relay = Some("r".repeat(255));
        let why = publish(&huge, &a.sign, &a.seal, NOW).unwrap_err();
        assert!(why.starts_with("not one of"), "{why}");
    }

    /// A device whose clock trails the last publisher's still outranks the
    /// record it read, which a relay would otherwise refuse; one ahead
    /// stamps its own clock.
    #[test]
    fn a_publish_outranks_the_record_it_read_whatever_its_clock() {
        let a = keys(7);
        let ahead = publish(&chains(1, 1), &a.sign, &a.seal, NOW + 60_000_000).unwrap();
        let seq = |body: &str| {
            let b = data_encoding::HEXLOWER.decode(body.as_bytes()).unwrap();
            super::seq(&b).unwrap()
        };
        assert_eq!(stamp(NOW, Some(&ahead)), NOW + 60_000_001);
        let next = publish(&chains(1, 1), &a.sign, &a.seal, stamp(NOW, Some(&ahead))).unwrap();
        assert!(seq(&next) > seq(&ahead));
        assert_eq!(stamp(NOW + 120_000_000, Some(&ahead)), NOW + 120_000_000);
        assert_eq!(stamp(NOW, None), NOW);
    }

    /// A device publishes what it holds and what the record held besides.
    #[test]
    fn a_device_publishes_its_chains_and_keeps_the_records_others() {
        let held = chains(2, 2);
        let mut mine = chains(1, 1);
        mine.chains[0].members = vec![hex(&[9; 32])];
        let both = union(mine.clone(), Some(held.clone()));
        assert_eq!(both.chains.len(), 2);
        assert_eq!(both.chains[0], mine.chains[0]);
        assert_eq!(both.chains[1], held.chains[1]);
    }

    /// A record a datum before da_buol0ko5 signed, version 1, still opens:
    /// no vault, no pages.
    #[test]
    fn a_version_one_record_opens_with_no_vault_and_no_pages() {
        let a = keys(7);
        let mut v1 = vec![1, 0];
        put(&mut v1, b"01kb");
        put(&mut v1, b"datum");
        v1.push(1);
        v1.extend_from_slice(&[5; 32]);
        let p = sealed_packet(NAME, &a.sign, &a.seal, &v1).unwrap();
        let r = open(&signed(&a.sign, NOW, &p), &public(&a.sign), &a.seal).unwrap();
        assert_eq!(r.chains[0].vault, None);
        assert_eq!(r.chains[0].pages, 0);
        assert_eq!(r.chains[0].members, [hex(&[5; 32])]);
    }

    fn devices(n: usize) -> Vec<Device> {
        (0..n)
            .map(|i| Device {
                id: hex(&[i as u8; 32]),
                label: format!("laptop number {i} of the household"),
                kind: KINDS[i % 4].0.into(),
            })
            .collect()
    }

    /// A chain's devices take as many pages as they need, each under its own
    /// key from the PRF, and read back whole and in order; another chain's
    /// page, another page number or another account's keys read nothing.
    #[test]
    fn a_chains_devices_page_and_read_back_whole() {
        let prf = [3; 32];
        let k = crate::db::sync::chain::account_keys(&prf);
        let all = devices(40);
        let pages = publish_pages(&prf, &k.seal, "01kbchain", &all, NOW).unwrap();
        assert!(pages.len() > 2, "{}", pages.len());
        let mut read = Vec::new();
        for (n, (name, body)) in pages.iter().enumerate() {
            assert_eq!(*name, z32(&public(&page_key(&prf, "01kbchain", n as u8))));
            read.extend(open_page(body, &prf, &k.seal, "01kbchain", n as u8).unwrap());
        }
        assert_eq!(read, all);
        let (_, first) = &pages[0];
        assert_eq!(open_page(first, &prf, &k.seal, "01kbother", 0), None);
        assert_eq!(open_page(first, &prf, &k.seal, "01kbchain", 1), None);
        let other = crate::db::sync::chain::account_keys(&[4; 32]);
        assert_eq!(
            open_page(first, &[4; 32], &other.seal, "01kbchain", 0),
            None
        );
        assert_eq!(open_page(first, &prf, &other.seal, "01kbchain", 0), None);
        assert!(publish_pages(&prf, &k.seal, "c", &[], NOW)
            .unwrap()
            .is_empty());
        let bad = Device {
            id: "zz".into(),
            ..devices(1)[0].clone()
        };
        assert!(publish_pages(&prf, &k.seal, "c", &[bad], NOW)
            .unwrap_err()
            .contains("no device id"));
    }
}
