//! The sync chain (da-odwc7): signed membership. A copy in a chain accepts
//! ops only from the endpoints the chain admitted.
//!
//! - **Open or locked (da-6177s).** A chain whose admin set is empty is
//!   OPEN: every live member may write what an admin writes, signed by its
//!   own endpoint key like any op of its. The first `add_admin` — any
//!   member's, first-come by design — LOCKS it: from then on those acts take
//!   an admin's signature. Every sync is between members of a chain.
//!
//! - **Records.** Chain records are ops of their own kind (`chain`, under the
//!   hid [`CHAIN_HID`], so an op's `deps` are the records its writer had
//!   seen), synced like any op but folded into membership, not entries. The
//!   op's `effect` is the record: a `type`, the `chain` id, `created`, and
//!   the type's own keys.
//! - **Admin signature.** In a locked chain every record but `admit` and a
//!   member's describe of itself carries `sig`, an admin
//!   key's signature over [`record_digest`] (SHA-256 of the canonical record
//!   without `sig`). An admin key is `ed25519:<hex>` — a raw key held in a
//!   file, for tests and headless setups — or a passkey, `es256:<SEC1
//!   point>` / `eddsa:<key>` (base64url), whose `sig` is an approval code:
//!   a WebAuthn assertion whose challenge is that digest (see
//!   [`verify_assertion`]).
//! - **Fold.** Membership is the fold of every chain op held, in
//!   `(hlc, endpoint)` order, each record checked against the fold before
//!   it. It reads only the SET of records, so every copy holding them
//!   agrees; a record that fails its check stays held and does nothing.
//!   - `genesis {admins, label}`: the first admin keys, signed by one of
//!     them, or none (an open chain); its writer becomes the first member.
//!     One per chain.
//!   - `invite {invite_id, secret_hash, expires, caps}`: pre-authorised, so
//!     any member admits its redeemer; one-time, until `expires`. `caps`
//!     holds the role it grants: `{"role": "reader"}` or `"writer"`, or `{}` for a member;
//!     and `person`, whose device it admits where another's (da_31jt4m03).
//!     An account's join invite names its `redeemer`, the one endpoint it
//!     admits (da-3bkpl): see `chain/redeemer.rs`.
//!   - `admit {endpoint, label, via, secret}`: unsigned, written by the
//!     member that redeemed invite `via`, valid while the invite is unused
//!     and unexpired and `secret` hashes to it. The secret is carried so
//!     every copy can check the admitter had it: members hold the invite's
//!     hash, and without the secret any of them could admit anyone through
//!     an open invite. Once the admit folds, the invite is used and the
//!     secret admits no one.
//!   - `admit {endpoint, label, via: "account", sig}` (da_6t1l0ltg): a
//!     device admitting itself, a full member, signed by an admin key, the
//!     account's. See `chain/account_admit.rs`.
//!   - `standing {device, caps, label, expires?}` (da-zkwiu): a code's
//!     admission, an admin act; each `claim`, its endpoint's own op
//!     (da-tkbtu), admits a session of it (docs/sync-vault.md §4.2), and
//!     `revoke_standing {device, sessions?}` ends it. See `chain/standing.rs`.
//!   - `revoke {endpoint, seq?}`, `add_admin {key, label}`, `remove_admin {key}`
//!     — the last only when the record says `unlock: true` (da-aam46),
//!     which opens the chain again. Every act is judged at its own HLC, so
//!     a member's act refused while the chain was locked stays refused, and
//!     only its acts after the unlock count.
//!   - `purge {endpoint}` (da-ry11c): every op the endpoint signed is set
//!     aside — refused, its entries folded again without them — and it is
//!     revoked from that HLC on, until a fresh invite re-admits it.
//!     An admin act, as a revoke is; no copy purges itself. `unpurge
//!     {endpoint}` is no longer written (da-q4rau: a rejoin undoes a
//!     purge), but one a chain holds still folds as it always did: the
//!     ops come back, the revoke standing, while the purge is the newest
//!     act about it.
//!   - `wipe {scope}` (da-qzrj9): the chain-wide purge, `sync chain purge
//!     --data | --all`. Every entry op made before it is gone on every copy
//!     holding it — its body, its entry and their history scrubbed, its seq
//!     kept so no vector waits on it — and so is what a copy held of them.
//!     An admin act, as a revoke is. `all` DISSOLVES the chain too: the fold
//!     takes no record after it, and a copy holding it is in no chain to its
//!     user, while it keeps its key and the records, to pass the order on.
//!   - `role {endpoint, role, seq?}` (da-9yvb6): `member`, `reader` or `writer`
//!     from its HLC on, or past its `seq` (da-l0as8), an admin act like a revoke. A writer (da-o5o6m)
//!     writes entries as a member does and no chain record but its own
//!     describe and departure, and serves as a reader does: its own ops
//!     alone, so only a member relays. A reader's or writer's `role` or
//!     invite `caps` may carry a filter (da-u81u1): `fields`, the fields it
//!     is sent (a writer's may be none), and `of`, how many the database
//!     had when it was written. The latest record's filter is what it is
//!     sent, and each write is bounded by its own step's; one without
//!     `fields` clears it.
//!   - `describe {endpoint, client, label, kind, user, host, db, auto}`
//!     (da-rcb5m): what a member is — the client it runs in (one per CLI
//!     data directory or browser profile, shared by every db there, so one
//!     installation's copies group as one client — da-lfsei), its label,
//!     `cli` or `web`, and the user, host and database name it runs as.
//!     With `auto` its label was not given, and is assembled from those
//!     pieces ([`Chain::assemble`], da-xijlw); `label` is then only what a
//!     copy before it shows. The latest per endpoint wins. Unsigned when an
//!     endpoint describes ITSELF; about another member, an admin act.
//!     Its own carries `device_key` and `device_sig` (da-n0uj1.2): its
//!     install's device key, one per data directory or browser profile, and
//!     that key's signature saying this endpoint in this chain is its own
//!     ([`bind_device`]), so one install's copies in every chain are one
//!     device. A bad or missing one binds nothing; a describe of another
//!     member leaves its binding as it was.
//!
//!   - `grant {to, eph, sealed}` (da-n0uj1.4): a message to the device
//!     whose key is `to`, sealed so only it opens it ([`seal_grant`]): an
//!     invite to ANOTHER chain, which a device it shares this one with
//!     joins without a ticket carried by hand. Any live member that is no
//!     reader writes one, unsigned by an admin even in a locked chain: it
//!     changes nothing in this one. Its `expires` is in the clear, and
//!     `own_eph` and `own_sealed` seal what it grants, with no ticket, to the
//!     device that wrote it (da-pofki), so `sync status` says what each reads.
//!     One whose `to` is no device ([`seal_where`], da-kvp9q) says where a
//!     device that joined by a grant serves that other chain, to whoever
//!     holds a grant of it: readable with its chain id alone.
//!
//!   - `erase {endpoint}` (da-n0uj1.6, `sync chain expel --wipe`): an order that
//!     the member delete its own copy of the database, and a revoke from
//!     its HLC on, an admin act as a revoke is; no copy orders itself. Each
//!     member that writes carries the order to it ([`Db::sync_wipe_order`]),
//!     and the copy obeys once its own fold takes it
//!     ([`Db::sync_wipe_obey`]). Until then it is an expel: a copy that never
//!     comes back is never made to delete anything.
//!   - `erased {endpoint}`: a member heard the copy say it obeyed, over a
//!     connection the copy's key authenticated, and no member carries the
//!     order any more. A message, as a grant is: unsigned by an admin.
//!
//!   - `leave {endpoint}` (da-dsob1): a member's departure, which it signs
//!     itself before it forgets the chain — unsigned by an admin, and the
//!     one act a reader writes but its describe. From its HLC on the member
//!     is out as a revoked one is: dialled by no one, served nothing, and
//!     its ops before it stand. No copy leaves for another.
//!
//!   - `pin {version}` (da-w8zp5): the version, `3.<minor>` or
//!     `3.<minor>.<height>`, no member's upgrade goes past; an empty one
//!     unpins. The latest stands. An admin act, as a revoke is.
//!   - `vault_key {audience, epoch, public, to, eph, sealed}` (da-vj9iq): a
//!     sync vault's key, its secret sealed to one holder. A full member's
//!     message, refused from a reader, a writer or an agent, and sealed to
//!     a live holder of its audience alone. See `chain/vault_key.rs`.
//!   - `vault_names {to, eph, sealed, key, store}` (da-jwhg0): the vault's names key and
//!     pinned store, sealed to one holder. See `chain/vault_names.rs`.
//!   - `vault_grant {store, access, grant, to, eph, sealed}`
//!     (da_7qwl86wl): the person's grant to that store, sealed to one
//!     holder. See `chain/vault_grant.rs`.
//!   - `upgrade {datum}`: a member asks every member to upgrade to the newest
//!     release now, `datum` the version it named, where it knew one. A
//!     message, as a grant is: each member fetches and verifies the release
//!     itself, and a pin still holds. The latest stands.
//!
//!   An `admit` of an endpoint the chain lists already RE-ADMITS it
//!   (da-j8c4l): a revoked device rejoins by a fresh invite as a new one
//!   joins, keeping its endpoint, its first admission and its label, its
//!   revoke cleared and its role the invite's from the revoke on. Its ops
//!   then fold as any member's, those it made while out among them. A
//!   PURGED device rejoins as at a first connection (da-q4rau): its purge
//!   goes too, so every op it made folds back in on every copy.
//!
//!   Every record but a genesis must be written by a member — a member
//!   that is no reader, but for a describe or a leave of itself — and the same
//!   record twice does nothing the second time. Every label a record
//!   carries must pass [`label_problem`]: each is printed on every member.
//! - **Enforcement.** An entry op is allowed when its endpoint is a member,
//!   was no reader when it made it, and, if revoked, made it before the
//!   revoke ([`Chain::allows`]): admitting an endpoint vouches for the data
//!   it brings, and a reader's is refused whenever it was made. A copy with
//!   no chain allows every op. «When» is the op's seq where the `role`,
//!   `revoke` or `erase` carries the `seq` of the endpoint's ops it stands
//!   to (da-l0as8, F18): the signing copy's head of them, so an op past it is
//!   judged by the record whatever HLC its signer gave it. A `leave` is its
//!   own endpoint's op, so it stands to its own seq (da-3eomk). A `revoke`
//!   or `erase` from before that carries no seq, and nothing in it names the
//!   endpoint's ops, so it goes by the HLC. A role's filter is judged with it ([`Step`]),
//!   and so is every chain record but a role or revoke, by the whole fold (da-va3vp).
//! - **Deps are a claim.** An op's `deps` say what its writer had seen,
//!   and its writer chooses them as it chooses its HLC: an op naming a seq
//!   this copy does not hold yet is held, not refused (`sync_apply`), so a
//!   writer may name a seq not yet signed and wait for it. No rule reads
//!   deps as proof of having seen. The vault key's (`chain/vault_key.rs`)
//!   reads them the other way: a writer that says it saw a record must have
//!   been a full member after it.
//! - **Readers (da-9yvb6)** are served everything and serve only their own
//!   ops: they never relay. A reader's copy refuses a write locally. A
//!   filtered reader (da-u81u1) is served only its fields' entries, each
//!   with its spec, and every chain record (`sync.rs`).

use std::collections::{BTreeMap, BTreeSet};

use data_encoding::BASE64URL_NOPAD;
use ed25519_dalek::{Signer, SigningKey};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{
    check_signature, device_secret, digest, endpoint, hex, parse_hlc, push, reconsider,
    relabel_conflicts, settle, sha256_hex, sign_uncovered, unhex, ApplySummary, Op, AHEAD,
};
use crate::db::Db;
use crate::error::{DatumError, Refusal, Result};
use crate::time::{parse_millis, system_timestamp, TimestampExt};

mod account_admit;
mod account_door;
mod assertion;
use assertion::AdminKey;
mod forked;
pub(super) use forked::forks;
mod redeemer;
mod roles;
mod seal;
mod standing;
mod vault_grant;
mod vault_key;
mod vault_names;
pub use account_admit::ACCOUNT;
pub(crate) use account_admit::SIGN_IN_AGAIN;
pub(crate) use account_door::door_chain;
pub use account_door::{account_doors, AccountDoor};
use redeemer::admits_other;
use roles::cut;
pub use roles::Step;
pub use seal::SEAL_V;
use seal::{open_under, seal_under, unread_seal, GRANT};
use standing::reader_holds;
pub use standing::{Standing, NEW_CODE, STANDING};
pub use vault_grant::{vault_grant_given, vault_shares, Access, VaultGrant};
pub use vault_key::{key_id, VaultKey, VaultSecret, ALL};
pub use vault_names::{names_commit, store_commit, Names, NamesHeld, VaultNames};

/// The fewest characters of an id that may name it: a one-letter prefix
/// revoking whichever endpoint happens to start with it is a footgun.
pub const MIN_PREFIX: usize = 4;

/// What a member not yet holding an invite says to its redeemer, which
/// `join` takes as a cue to try the ticket's next address.
pub const UNKNOWN_INVITE: &str = "unknown invite";

/// The longest label a member or an admin may carry, in characters.
pub const MAX_LABEL: usize = 64;

/// Why `label` may not name a member or an admin, if it may not. A label is
/// printed on every member's terminal, so a control character (Unicode Cc:
/// C0, DEL, C1) is refused — an escape there clears or retitles the screen —
/// and so is a bidi control, which lets one label display as another's.
pub fn label_problem(label: &str) -> Option<String> {
    let bidi = crate::visible::is_bidi_control;
    if let Some(c) = label.chars().find(|c| c.is_control() || bidi(*c)) {
        let what = match c.is_control() {
            true => "a control character",
            false => "a bidi control",
        };
        return Some(format!(
            "a label cannot contain {what} (U+{:04X}): {label:?}",
            c as u32
        ));
    }
    let n = label.chars().count();
    (n > MAX_LABEL).then(|| format!("a label is at most {MAX_LABEL} characters, not {n}"))
}

/// `s` within a label's rules, whatever it holds: at most `max`
/// characters, each one a label may carry.
pub fn fit(s: &str, max: usize) -> String {
    s.chars()
        .filter(|c| label_problem(&c.to_string()).is_none())
        .take(max)
        .collect()
}

/// `user@host (db)`, of the pieces given (da-xijlw).
pub fn assembled(user: Option<&str>, host: &str, db: Option<&str>) -> String {
    let user = user.map_or(String::new(), |u| format!("{u}@"));
    let db = db.map_or(String::new(), |d| format!(" ({d})"));
    fit(&format!("{user}{host}{db}"), MAX_LABEL)
}

/// A client id every member can print (`<kind> on <client>`): not blank,
/// and within a label's rules. `client_id()` mints a ULID, but
/// `DATUM_CLIENT_ID` names any — datum.day's is `web-` and eight more
/// (da-6kpj5).
fn is_client_id(s: &str) -> bool {
    !s.trim().is_empty() && label_problem(s).is_none()
}

/// Why a reader's op is refused.
const READER: &str = "a reader in the sync chain: it receives, and can't write";

/// Why a writer's chain record is refused.
const WRITER: &str = "a writer in the sync chain: it writes entries, and no chain records";

/// The hid every chain op is filed under.
pub const CHAIN_HID: &str = "~chain";
/// A passkey assertion is valid for this relying party alone.
pub const RP_ID: &str = "datum.day";
pub const ORIGIN: &str = "https://datum.day";

// ─── Admin keys and their signatures ────────────────────────────────────────

/// What an admin signs: the record without its `sig` or `batch`.
pub fn record_digest(record: &Value) -> [u8; 32] {
    let mut unsigned = record.clone();
    if let Some(m) = unsigned.as_object_mut() {
        m.remove("sig");
        m.remove("batch");
    }
    digest(&unsigned)
}

/// `batch` for records an admin approves at once (da-7bjai): each one's
/// [`record_digest`], hex. The admin signs the list's digest, and each
/// record carries the list beside that `sig`, so the chain takes a record
/// only as the list names it.
pub fn batch(records: &[Value]) -> Value {
    records.iter().map(|r| hex(&record_digest(r))).collect()
}

/// The admin key of an Ed25519 secret held in a file.
pub fn ed25519_admin_key(secret: &[u8; 32]) -> String {
    format!(
        "ed25519:{}",
        hex(SigningKey::from_bytes(secret).verifying_key().as_bytes())
    )
}

/// `sig` for a record, signed with an Ed25519 admin secret.
pub fn sign_ed25519(record: &Value, secret: &[u8; 32]) -> String {
    hex(&SigningKey::from_bytes(secret)
        .sign(&record_digest(record))
        .to_bytes())
}

/// A new Ed25519 admin secret, hex, for a key file.
pub fn new_admin_secret() -> String {
    hex(&SigningKey::from_bytes(&rand::random()).to_bytes())
}

/// The secret a key file holds.
pub fn read_admin_secret(text: &str) -> Option<[u8; 32]> {
    unhex::<32>(text.trim())
}

// ─── The account a passkey signs in to (da-nf1p4) ───────────────────────────

pub use super::account::{account_keys, AccountKeys, ACCOUNT_PRF_SALT};

/// The separator of an invite carried in its own secret, which is hex.
const CARRIED: char = '.';

/// The secret a device signed in redeems an invite of its own with
/// (da-nf1p4): `secret`, then the `invite` record the account key signed. A
/// member not holding that invite writes it as its own, the account key
/// being an admin, and then admits; so a device joins the account's chain
/// with no other device's invite, and the chain's rules are unchanged.
pub fn carry_invite(secret: &str, invite: &Value) -> String {
    let record = BASE64URL_NOPAD.encode(invite.to_string().as_bytes());
    format!("{secret}{CARRIED}{record}")
}

/// A redeemer's secret, and the invite it carries, if it carries one.
pub fn carried_invite(secret: &str) -> (&str, Option<Value>) {
    let Some((plain, record)) = secret.split_once(CARRIED) else {
        return (secret, None);
    };
    let record = BASE64URL_NOPAD.decode(record.as_bytes()).ok();
    (plain, record.and_then(|r| serde_json::from_slice(&r).ok()))
}

/// What a device key signs to say an endpoint is one of its install's.
fn binding(chain: &str, endpoint: &str) -> Vec<u8> {
    format!("datum device binding\nchain {chain}\nendpoint {endpoint}").into_bytes()
}

/// `device_key` and `device_sig` for a describe: the device secret's public
/// half, and its signature binding `endpoint` in `chain` to it.
pub fn bind_device(secret: &[u8; 32], chain: &str, endpoint: &str) -> (String, String) {
    let key = SigningKey::from_bytes(secret);
    let sig = key.sign(&binding(chain, endpoint));
    (hex(key.verifying_key().as_bytes()), hex(&sig.to_bytes()))
}

/// The device a describe binds its endpoint to, when its `device_sig` is
/// its `device_key`'s over its chain and endpoint: else none.
fn bound_device(r: &Value) -> Option<String> {
    let key = ed25519_dalek::VerifyingKey::from_bytes(&unhex(r["device_key"].as_str()?)?).ok()?;
    let sig = ed25519_dalek::Signature::from_bytes(&unhex(r["device_sig"].as_str()?)?);
    let signed = binding(r["chain"].as_str()?, r["endpoint"].as_str()?);
    key.verify_strict(&signed, &sig).ok()?;
    Some(hex(key.as_bytes()))
}

/// `eph` and `sealed` for a grant to the device key `to`: `payload` sealed
/// so that only the holder of `to`'s secret opens it ([`open_grant`]).
pub fn seal_grant(to: &str, payload: &Value) -> std::result::Result<(String, String), String> {
    seal_under(GRANT, to, payload.to_string().as_bytes())
}

/// What a grant to this install's device says, when it is to it: none for a
/// grant to another, or one this device's key does not open.
pub fn open_grant(g: &Grant) -> Option<Value> {
    let secret = SigningKey::from_bytes(&device_secret()?);
    if unhex::<32>(&g.to)? != secret.verifying_key().to_bytes() {
        return None;
    }
    serde_json::from_slice(&open_under(GRANT, &secret, &g.eph, &g.sealed)?).ok()
}

/// What datum.day sends a waiting `datum sync login` (da-mzqs4): the PRF
/// output `prf` and the login's `nonce`, sealed to the CLI's device key `to`
/// as a grant is, as JSON.
pub fn seal_login(to: &str, nonce: &str, prf: &[u8; 32]) -> std::result::Result<String, String> {
    let (eph, sealed) = seal_grant(
        to,
        &serde_json::json!({"login": nonce, "account": hex(prf)}),
    )?;
    Ok(serde_json::json!({"v": SEAL_V, "eph": eph, "sealed": sealed}).to_string())
}

/// The device key and nonce a `datum sync login` link names: its fragment
/// is base32 of the wire crate's `Login`, `{"addr": {"id": …}, "nonce": …}`.
pub fn login_of(link: &str) -> Option<(String, String)> {
    let code = link
        .rsplit('#')
        .next()
        .unwrap_or(link)
        .trim()
        .to_uppercase();
    let bytes = data_encoding::BASE32_NOPAD.decode(code.as_bytes()).ok()?;
    let l: Value = serde_json::from_slice(&bytes).ok()?;
    Some((
        l["addr"]["id"].as_str()?.into(),
        l["nonce"].as_str()?.into(),
    ))
}

/// The code a `datum sync login` shows beside its link, and datum.day beside
/// the sign-in it asks for (da-ntp5c): the first 16 hex characters of the
/// device key `id`, in groups of 4 (`8a88 e3dd 7409 f195`). 64 bits, since the
/// key is long-lived and a matching one could be ground in advance; datum.day's
/// `loginCode` (`web/src/lib/syncView.ts`) must say the same.
pub fn login_code(id: &str) -> String {
    let id: Vec<char> = id.chars().take(16).collect();
    id.chunks(4)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The PRF output a login's `message` carries, when this install's device
/// key opens it and it names `nonce`: else why it is refused.
pub fn open_login(message: &[u8], nonce: &str) -> std::result::Result<[u8; 32], String> {
    let m: Value = serde_json::from_slice(message).map_err(|_| "not a sign-in")?;
    if let Some(why) = unread_seal(&m, "sign-in") {
        return Err(why);
    }
    let to = SigningKey::from_bytes(&device_secret().ok_or("this install has no device key")?);
    let field = |k: &str| m[k].as_str().unwrap_or_default().to_string();
    let p = open_grant(&Grant {
        to: hex(to.verifying_key().as_bytes()),
        eph: field("eph"),
        sealed: field("sealed"),
        hlc: String::new(),
        by: String::new(),
        expires: None,
        own: None,
    })
    .ok_or("sealed to another device's key")?;
    if p["login"] != nonce {
        return Err("for another login: run `datum sync login` again and open its link".into());
    }
    p["account"]
        .as_str()
        .and_then(unhex::<32>)
        .ok_or_else(|| "no account in it".into())
}

/// What a grant this install's device wrote says of itself, by its `own`
/// seal: none for another's, or a record from before it (da-pofki).
pub fn open_own_grant(g: &Grant) -> Option<Value> {
    let (eph, sealed) = g.own.clone()?;
    open_grant(&Grant {
        to: hex(&SigningKey::from_bytes(&device_secret()?)
            .verifying_key()
            .to_bytes()),
        eph,
        sealed,
        hlc: String::new(),
        by: String::new(),
        expires: None,
        own: None,
    })
}

/// The `to` of a grant saying where ([`seal_where`]): hex of 32 bytes, which
/// the fold asks of a `to` in every build, and no device's key, so a build
/// before it passes the record on and opens none.
const TO_NOBODY: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// A where's `eph`, which finds it, and its key: both of the chain's id alone.
fn where_keys(chain: &str) -> (String, aes_gcm::Key<aes_gcm::Aes256Gcm>) {
    let hash = |what: &str| {
        Sha256::new()
            .chain_update(what)
            .chain_update(chain)
            .finalize()
    };
    (hex(&hash("datum where tag\n")), hash("datum where key\n"))
}

/// `to`, `eph` and `sealed` for a grant record saying that a member of
/// `chain` serves at `addr` (da-kvp9q): a grant's ticket is made before its
/// fellow grantees have joined, so names none of them. Its key is the chain's
/// id, which only a grant of that chain or its own records tell: the carrier's
/// other devices read neither the chain nor the address.
pub fn seal_where(chain: &str, addr: &Value) -> std::result::Result<[String; 3], String> {
    use aes_gcm::aead::{Aead, KeyInit};
    let (tag, key) = where_keys(chain);
    // Many copies write under this key, so unlike a grant's a nonce of its own.
    let nonce: [u8; 12] = rand::random();
    let sealed = aes_gcm::Aes256Gcm::new(&key)
        .encrypt((&nonce).into(), addr.to_string().as_bytes())
        .map_err(|_| "sealing failed")?;
    let held = [&nonce[..], &sealed].concat();
    Ok([TO_NOBODY.into(), tag, BASE64URL_NOPAD.encode(&held)])
}

/// Whether `g` says where a member of `chain` serves.
pub fn says_where(g: &Grant, chain: &str) -> bool {
    g.to == TO_NOBODY && g.eph == where_keys(chain).0
}

/// The address `g` says a member of `chain` serves at, when it says one.
pub fn open_where(g: &Grant, chain: &str) -> Option<Value> {
    use aes_gcm::aead::{Aead, KeyInit};
    if !says_where(g, chain) {
        return None;
    }
    let held = BASE64URL_NOPAD.decode(g.sealed.as_bytes()).ok()?;
    let nonce_len = 12;
    let (nonce, sealed) = (held.len() > nonce_len).then(|| held.split_at(nonce_len))?;
    let opened = aes_gcm::Aes256Gcm::new(&where_keys(chain).1)
        .decrypt(nonce.into(), sealed)
        .ok()?;
    serde_json::from_slice(&opened).ok()
}

/// The hash an invite record carries of its secret.
pub fn secret_hash(secret: &str) -> String {
    sha256_hex(secret)
}

/// The secret a ticket or join link carries (`datum_sync_wire::Ticket`:
/// base32 of its JSON, after any `#`), for a build with no network to read.
pub fn ticket_secret(ticket: &str) -> Option<String> {
    let t = ticket.rsplit('#').next()?.trim().to_uppercase();
    let json: Value =
        serde_json::from_slice(&data_encoding::BASE32_NOPAD.decode(t.as_bytes()).ok()?).ok()?;
    Some(json["secret"].as_str()?.to_string())
}

/// Where a passkey approves `record`: the record rides in the fragment,
/// which never reaches a server.
pub fn approve_link(record: &Value) -> String {
    format!(
        "{ORIGIN}/sync/approve#{}",
        BASE64URL_NOPAD.encode(super::canonical_json(record).as_bytes())
    )
}

/// Where a passkey approves `records` at once: the fragment is a list of
/// each one's canonical JSON, as text, so the page signs the [`batch`] of
/// exactly what it shows (`approve` in `web/src/lib/passkey.ts`).
pub fn approve_batch_link(records: &[Value]) -> String {
    let texts: Value = records.iter().map(super::canonical_json).collect();
    format!(
        "{ORIGIN}/sync/approve#{}",
        BASE64URL_NOPAD.encode(texts.to_string().as_bytes())
    )
}

/// What an approve link's fragment (or the fragment alone) reads as.
fn approve_fragment(link: &str) -> Option<Value> {
    let fragment = link.rsplit('#').next()?.trim();
    serde_json::from_slice(&BASE64URL_NOPAD.decode(fragment.as_bytes()).ok()?).ok()
}

/// The record an approve link carries: none for a batch's.
pub fn approve_record(link: &str) -> Option<Value> {
    approve_fragment(link).filter(Value::is_object)
}

/// Every record an approve link carries: its one, or a batch's.
pub fn approve_records(link: &str) -> Option<Vec<Value>> {
    match approve_fragment(link)? {
        Value::Array(texts) => texts
            .iter()
            .map(|t| {
                serde_json::from_str(t.as_str()?)
                    .ok()
                    .filter(Value::is_object)
            })
            .collect::<Option<Vec<Value>>>()
            .filter(|r| !r.is_empty()),
        v => v.is_object().then(|| vec![v]),
    }
}

/// The admin key of a passkey, from what the browser hands over at creation:
/// `{"alg": -7 | -8, "publicKey": <base64url SPKI DER>}` (`getPublicKey()`).
pub fn passkey_admin_key(json: &Value) -> std::result::Result<String, String> {
    // The DER before the key bytes: fixed for each curve.
    const P256: &str = "3059301306072a8648ce3d020106082a8648ce3d030107034200";
    const ED25519: &str = "302a300506032b6570032100";
    let spki = json["publicKey"]
        .as_str()
        .and_then(|s| BASE64URL_NOPAD.decode(s.as_bytes()).ok())
        .ok_or("publicKey is not base64url")?;
    let (kind, prefix, len) = match json["alg"].as_i64() {
        Some(-7) => ("es256", P256, 65),
        Some(-8) => ("eddsa", ED25519, 32),
        _ => return Err("alg must be -7 (ES256) or -8 (EdDSA)".into()),
    };
    let key = spki
        .strip_prefix(unhex_vec(prefix).as_slice())
        .filter(|k| k.len() == len)
        .ok_or("publicKey is not an SPKI key of that alg")?;
    let key = format!("{kind}:{}", BASE64URL_NOPAD.encode(key));
    AdminKey::parse(&key)?;
    Ok(key)
}

fn unhex_vec(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .filter_map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok())
        .collect()
}

// ─── The fold ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct Admin {
    pub key: String,
    pub label: String,
    /// The HLC of the record that added it.
    pub added: String,
}

#[derive(Debug, Clone, Default)]
pub struct Member {
    pub endpoint: String,
    pub label: String,
    pub admitted: String,
    /// `genesis` or `invite <id>`.
    pub via: String,
    /// From its latest `describe`: its client id and `cli` / `web`.
    pub client: Option<String>,
    pub kind: Option<String>,
    /// From its latest `describe` (da-xijlw): the user, host and database
    /// name it runs as, and whether its label is assembled from them.
    pub user: Option<String>,
    pub host: Option<String>,
    pub db: Option<String>,
    pub auto: bool,
    /// The device key its own latest `describe` bound it to (da-n0uj1.2).
    pub device: Option<String>,
    /// `device` is its standing admit's (da-zkwiu), which a later admission clears.
    pub(super) claimed: bool,
    /// Admitted by a standing record that had admitted another endpoint
    /// before: its device coming back, which is no news (da-w27bp).
    pub(super) returned: bool,
    /// The HLC of a member's admit, from before the floor, vouching for
    /// another copy of its device: the old rule retired it there, and a
    /// `revoke_standing` from before the floor still does (da_z6h7cw1d).
    pub(super) superseded: Option<String>,
    /// The HLC of the revoke: its ops from then on are refused.
    pub revoked: Option<String>,
    /// The seq of its ops the revoke stands to (da-l0as8): where it carries
    /// one, its ops past it are refused whatever their HLC, and not by it.
    pub revoked_seq: Option<i64>,
    /// The HLC of its purge (da-ry11c): every op of its is refused.
    pub purged: Option<String>,
    /// The seq its unjoin says its records stand to, which its vault grants
    /// are held to; none in one from before da_7qwl86wl.
    pub(super) purged_seq: Option<i64>,
    /// The HLC of its departure (da-dsob1): revoked from then on too.
    pub left: Option<String>,
    /// The HLC of the order that it delete its copy (da-n0uj1.6), and of the
    /// record that it did.
    pub erase: Option<String>,
    pub erased: Option<String>,
    /// The HLC of the newest act about it: an unpurge needs it to be the purge.
    pub(super) last_act: String,
    /// The HLC of its latest re-admission (da-j8c4l), if it rejoined.
    pub rejoined: Option<String>,
    /// Its role from each step on, oldest first: its admission's, then each
    /// `role` record's.
    pub roles: Vec<Step>,
    /// A reader's filter, from its latest role (da-u81u1): none, sent all.
    pub filter: Option<Filter>,
    /// The seq of its own `describe` that published its post-quantum key
    /// (da-mc16v), the least where several did: from it on, every op and
    /// record of its carries `sig_pq` ([`Chain::bare`]). It stands for good.
    pub pq_from: Option<i64>,
    /// Its vault grant as its own describe says it: `{store, works, at}`, null for none, unsaid none (da_oi2rlnh0).
    pub vault: Option<Value>,
}

/// What a filtered reader or writer is sent (da-u81u1): its fields'
/// entries, each with its spec — every field's where it names none — of
/// which, with a `window` (da-nflkk), those whose time is in the window and
/// the entry that set each field's state at its start; and with `specs`,
/// every field's spec and every alias, whatever its fields and window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    /// None: every field.
    pub fields: Option<BTreeSet<String>>,
    /// How many fields the database had when `fields` was written.
    pub of: i64,
    /// How far back it reaches, in seconds.
    pub window: Option<i64>,
    pub specs: bool,
}

impl Filter {
    /// A record's filter — `fields` and `of`, `window`, `specs` beside a
    /// `role` — or why it has none it may carry: only a copy that relays
    /// nothing is filtered, and only a writer's, or one sent every spec,
    /// may name no field (da-o5o6m): it is sent the chain's records alone.
    fn parse(r: &Value, role: Role) -> std::result::Result<Option<Filter>, String> {
        let given = |k: &str| r.get(k).filter(|v| !v.is_null());
        let specs = match given("specs") {
            None => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => return Err("a filter's `specs` is true or false".into()),
        };
        let window = match given("window") {
            None => None,
            Some(w) => match w.as_i64() {
                Some(w) if w > 0 => Some(w),
                _ => return Err("a filter's window is a number of seconds".into()),
            },
        };
        if given("fields").is_none() && window.is_none() && !specs {
            return Ok(None);
        }
        if role.relays() {
            return Err("only a reader or a writer is filtered".into());
        }
        let Some(list) = given("fields") else {
            return Ok(Some(Filter {
                fields: None,
                of: 0,
                window,
                specs,
            }));
        };
        let fields: BTreeSet<String> = list
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f.as_str().filter(|f| !f.is_empty()).map(Into::into))
            .collect();
        let none = fields.is_empty() && role != Role::Writer && !specs;
        if none || fields.len() != list.as_array().map_or(0, Vec::len) {
            return Err("a filter's fields are a list of field names".into());
        }
        match r["of"].as_i64() {
            Some(of) if of >= fields.len() as i64 => Ok(Some(Filter {
                fields: Some(fields),
                of,
                window,
                specs,
            })),
            _ => Err("a filter's `of` counts the database's fields, its own among them".into()),
        }
    }

    /// Whether its fields take `field`'s entries.
    pub fn admits(&self, field: Option<&str>) -> bool {
        field.is_some_and(|f| self.fields.as_ref().is_none_or(|s| s.contains(f)))
    }

    /// Whether it is judged by an entry's field alone, as before windows.
    pub fn by_field(&self) -> bool {
        self.fields.is_some() && self.window.is_none() && !self.specs
    }

    /// Whether everything it passes, `other` passes too: what a reader's
    /// marks made under `other` still answer for it.
    pub fn within(&self, other: &Filter) -> bool {
        let fields = match (&self.fields, &other.fields) {
            (_, None) => true,
            (Some(mine), Some(theirs)) => mine.is_subset(theirs),
            (None, Some(_)) => false,
        };
        let window = match (self.window, other.window) {
            (_, None) => true,
            (Some(mine), Some(theirs)) => mine <= theirs,
            (None, Some(_)) => false,
        };
        fields && window && (!self.specs || other.specs || other.fields.is_none())
    }

    /// The keys a record carries it by, which a mark repeats.
    pub fn to_json(&self) -> Value {
        let mut v = json!({});
        if let Some(f) = &self.fields {
            v["fields"] = json!(f);
            v["of"] = self.of.into();
        }
        if let Some(w) = self.window {
            v["window"] = w.into();
        }
        if self.specs {
            v["specs"] = true.into();
        }
        v
    }

    /// A filter from what [`Filter::to_json`] wrote, or a mark's bare
    /// list of fields (da-u81u1); none from anything else.
    pub fn from_json(v: &Value) -> Option<Filter> {
        let names = |l: &Value| -> Option<BTreeSet<String>> {
            l.as_array()?
                .iter()
                .map(|f| f.as_str().map(Into::into))
                .collect()
        };
        if v.is_array() {
            let fields = names(v)?;
            let of = fields.len() as i64;
            return Some(Filter {
                fields: Some(fields),
                of,
                window: None,
                specs: false,
            });
        }
        let fields = match v.get("fields").filter(|f| !f.is_null()) {
            Some(l) => Some(names(l)?),
            None => None,
        };
        Some(Filter {
            of: v["of"].as_i64().unwrap_or(0),
            fields,
            window: v["window"].as_i64(),
            specs: v["specs"].as_bool().unwrap_or(false),
        })
    }

    /// «filtered: 5 of 23 fields», «filtered: every field, the last 1d,
    /// every spec and alias»
    pub fn describe(&self) -> String {
        let mut said = match &self.fields {
            Some(f) => format!("filtered: {} of {} fields", f.len(), self.of),
            None => "filtered: every field".into(),
        };
        if let Some(w) = self.window {
            said.push_str(&format!(", the last {}", span(w)));
        }
        if self.specs {
            said.push_str(", every spec and alias");
        }
        said
    }

    /// What a copy this filter sends to reads (da_jevdt48z): «everything»,
    /// «the last 1d, every spec and alias», «nothing but the chain».
    pub fn reads(&self) -> String {
        let entries = match (&self.fields, self.window) {
            (None, None) => return "everything".into(),
            (None, Some(w)) => Some(format!("the last {}", span(w))),
            (Some(f), _) if f.is_empty() => None,
            (Some(f), w) => {
                let f: Vec<_> = f.iter().map(|f| format!("«{f}»")).collect();
                let w = w.map(|w| format!(" of the last {}", span(w)));
                Some(f.join(", ") + &w.unwrap_or_default())
            }
        };
        let specs = self.specs.then(|| "every spec and alias".to_string());
        let said: Vec<_> = entries.into_iter().chain(specs).collect();
        match said.is_empty() {
            true => "nothing but the chain".into(),
            false => said.join(", "),
        }
    }
}

/// A window's length as it was likely typed: `1d`, `36h`, `90m`, `45s`.
fn span(secs: i64) -> String {
    [(86_400, "d"), (3_600, "h"), (60, "m")]
        .into_iter()
        .find(|(n, _)| secs % n == 0)
        .map_or(format!("{secs}s"), |(n, u)| format!("{}{u}", secs / n))
}

/// What a member may write: a reader nothing but its own describe and
/// departure, a writer (da-o5o6m) entries too, and a member chain records
/// as well.
pub use datum_parse::cli::SyncRole as Role;

/// A record's role: none is a member.
fn role_of(v: &Value) -> std::result::Result<Role, String> {
    match v.as_str() {
        None if v.is_null() => Some(Role::Member),
        Some(r) => Role::parse(r),
        None => None,
    }
    .ok_or_else(|| format!("a role is member, reader or writer, not {v}"))
}

/// A purge order (da-qzrj9): every entry op made before `hlc` is gone.
#[derive(Debug, Clone)]
pub struct Wipe {
    pub hlc: String,
    /// `all` dissolves the chain too; `data` leaves it.
    pub all: bool,
    /// The endpoint that ordered it.
    pub by: String,
    /// A `db restore --hard --chain`'s (da-uk23v). Each copy a wipe of
    /// either kind reaches keeps what it held in a backup beside it
    /// ([`super::wipe`], da-acwey).
    pub restore: bool,
}

/// A `pin` or an `upgrade` record (da-w8zp5): who wrote it, when, and the
/// version it names, where it names one.
#[derive(Debug, Clone)]
pub struct Asked {
    pub version: Option<String>,
    pub hlc: String,
    pub by: String,
}

/// `(major, minor, height)` of a version as `datum --version` prints it
/// (`3.2.2503-beta (abc1234)`, a leading `datum ` or `v` read too) or as a pin
/// names it, the height `None` for `3.<minor>`.
pub fn version_parts(v: &str) -> Option<(u32, u32, Option<u32>)> {
    let v = v
        .trim()
        .trim_start_matches("datum ")
        .trim_start_matches('v');
    let core = v.split(['-', ' ']).next()?;
    let mut n = core.split('.').map(|p| p.parse::<u32>().ok());
    let (major, minor) = (n.next()??, n.next()??);
    let height = match n.next() {
        None => None,
        Some(h) => Some(h?),
    };
    n.next().is_none().then_some((major, minor, height))
}

/// Whether the build `datum` is past `pin`, which no upgrade moves a copy
/// to: a `3.<minor>` pin takes any build of that minor, so only a later minor
/// is past it. A version with no height is its minor's newest, and one that
/// does not read is past every pin.
pub fn past_pin(datum: &str, pin: &str) -> bool {
    match (version_parts(datum), version_parts(pin)) {
        (Some((m, n, _)), Some((pm, pn, None))) => (m, n) > (pm, pn),
        (Some((m, n, h)), Some((pm, pn, Some(ph)))) => (m, n, h.unwrap_or(u32::MAX)) > (pm, pn, ph),
        _ => true,
    }
}

/// Whether the build `datum` is `version` or newer; one that does not read
/// is neither.
pub fn at_least(datum: &str, version: &str) -> bool {
    version_parts(datum).is_some() && !past_pin(version, datum)
}

/// Whether no upgrade under `pin` moves the build `datum`: it is past the
/// pin, or at a pin that names a full version.
pub fn held_at(datum: &str, pin: &str) -> bool {
    let full = version_parts(pin).is_some_and(|(_, _, h)| h.is_some());
    past_pin(datum, pin) || full && at_least(datum, pin)
}

/// A `grant` record (da-n0uj1.4): sealed to the device key `to`.
#[derive(Debug, Clone)]
pub struct Grant {
    pub to: String,
    pub eph: String,
    pub sealed: String,
    /// Its HLC, and the endpoint that wrote it.
    pub hlc: String,
    pub by: String,
    /// When its invite expires, which any member of the carrier reads
    /// (da-pofki): none on a record from before it.
    pub expires: Option<String>,
    /// `eph` and `sealed` of what it says sealed to the device that wrote
    /// it, which [`open_own_grant`] opens: `sealed` is its device's alone,
    /// and the chain it grants is no other member's to read (da-pofki).
    pub own: Option<(String, String)>,
}

/// The person `r` names, if it names one a terminal may show.
fn person_of(r: &Value) -> Option<&str> {
    let named = |p: &&str| !p.is_empty() && label_problem(p).is_none();
    r["person"].as_str().filter(named)
}

/// Whether `expires`, RFC 3339, is before the wall time of `hlc`.
fn expired(hlc: &str, expires: &str) -> bool {
    let wall = parse_hlc(hlc).map(|(ms, _)| ms).unwrap_or(i64::MAX);
    let at = parse_millis(expires);
    wall > at.unwrap_or(i64::MIN)
}

#[derive(Debug)]
struct Invite {
    secret_hash: String,
    expires: String,
    used: bool,
    role: Role,
    filter: Option<Filter>,
    /// The one endpoint it admits, where it names one (da-3bkpl).
    redeemer: Option<String>,
    /// The other person whose device it admits, as its inviter named them (da_31jt4m03).
    person: Option<String>,
}

/// Membership: the fold of the chain's records.
#[derive(Debug, Default)]
pub struct Chain {
    /// Empty when no genesis is held: no chain.
    pub id: String,
    pub admins: Vec<Admin>,
    pub members: Vec<Member>,
    invites: BTreeMap<String, Invite>,
    /// Each device's standing admission, by its device key (da-zkwiu).
    pub standings: BTreeMap<String, Standing>,
    /// Each endpoint's own claim to a standing (da-tkbtu): its device key.
    claims: BTreeMap<String, String>,
    /// Each endpoint a standing admitted, an agent's copy, for good: its
    /// device key (da-ebxg5).
    agents: BTreeMap<String, String>,
    seen: BTreeSet<[u8; 32]>,
    /// The digests of the records the fold took.
    taken: BTreeSet<[u8; 32]>,
    /// The records that did nothing, by `(endpoint, seq)`, and why.
    pub rejected: BTreeMap<(String, i64), String>,
    /// The records whose writer the whole fold refuses (da-va3vp).
    late: BTreeMap<(String, i64), String>,
    /// Each removal of the last admin (da-aam46): the admin's label, and
    /// the HLC it was removed at.
    pub unlocks: Vec<(String, String)>,
    /// The admins removed and not added again, oldest first (da-eyxgc).
    pub removed_admins: Vec<Admin>,
    /// The purge orders taken, oldest first (da-qzrj9).
    pub wipes: Vec<Wipe>,
    /// The grants taken, oldest first (da-n0uj1.4).
    pub grants: Vec<Grant>,
    /// The version no member upgrades past, and the last ask to upgrade
    /// (da-w8zp5).
    pub pin: Option<Asked>,
    pub upgrade: Option<Asked>,
    /// The sync vault's keys taken, oldest first (da-vj9iq).
    pub vault_keys: Vec<VaultKey>,
    /// The sync vault's names key, sealed to each holder (da-jwhg0).
    pub vault_names: Vec<VaultNames>,
    /// The person's grants to the vaults' stores, sealed to each holder
    /// (da_7qwl86wl).
    pub vault_grants: Vec<VaultGrant>,
    /// Each removal of a vault key's holder, and what it held.
    removals: Vec<vault_key::Removal>,
    /// The vault keys whose writer says it saw a record after which it was
    /// no full member, and why: refused by the next pass ([`Chain::judged`]).
    deps_late: BTreeMap<(String, i64), String>,
    /// Each endpoint that signed two ops at one seq, and the lowest (da-nfzam).
    pub forks: BTreeMap<String, i64>,
    /// Each endpoint whose own account admission the fold last refused, and
    /// that no other record admits (da_6t1l0ltg).
    pub account_refused: BTreeSet<String>,
}

/// The wall time of an HLC, as RFC 3339.
pub fn hlc_time(hlc: &str) -> &str {
    hlc.split('/').next().unwrap_or(hlc)
}

impl Chain {
    /// Whether an invite is unused, expired or not.
    pub fn has_unused_invite(&self) -> bool {
        self.invites.values().any(|i| !i.used)
    }

    /// The invite `id`, while it admits: unused and not expired, and only
    /// if `secret` is its own. Its role, whether it is filtered, and when it
    /// expires (da-n0uj1.7).
    pub fn open_invite(&self, id: &str, secret: &str) -> Option<(Role, bool, &str)> {
        let i = self.invites.get(id).filter(|i| !i.used)?;
        let now = system_timestamp().to_rfc3339_secs();
        (i.expires.as_str() > now.as_str() && i.secret_hash == secret_hash(secret)).then_some((
            i.role,
            i.filter.is_some(),
            &i.expires,
        ))
    }

    /// The role of the invite whose secret is `secret`, and a filtered
    /// reader's fields: what its ticket says it admits (da-wm9wb).
    pub fn invite_of(&self, secret: &str) -> Option<(Role, Option<&Filter>)> {
        let hash = secret_hash(secret);
        let i = self.invites.values().find(|i| i.secret_hash == hash)?;
        Some((i.role, i.filter.as_ref()))
    }

    pub fn exists(&self) -> bool {
        !self.id.is_empty()
    }

    /// No admin: every member may write the admin acts.
    pub fn is_open(&self) -> bool {
        self.admins.is_empty()
    }

    /// The fold took `record`, whatever its `sig`: the same act, signed.
    pub fn holds(&self, record: &Value) -> bool {
        self.taken.contains(&record_digest(record))
    }

    /// The purge order that took an op made at `hlc`, if one did.
    pub fn wiped(&self, hlc: &str) -> Option<&Wipe> {
        self.wipes.iter().find(|w| hlc < w.hlc.as_str())
    }

    /// The order that dissolved the chain (`purge --all`), if one did.
    pub fn dissolved(&self) -> Option<&Wipe> {
        self.wipes.iter().find(|w| w.all)
    }

    pub fn member(&self, endpoint: &str) -> Option<&Member> {
        self.members.iter().find(|m| m.endpoint == endpoint)
    }

    /// Why an op of `endpoint` at `hlc`, its `seq`th, is refused, if it is.
    pub fn allows(&self, endpoint: &str, hlc: &str, seq: i64) -> std::result::Result<(), String> {
        self.live(endpoint, hlc, seq)?;
        match self.member(endpoint) {
            Some(m) if !m.role_at(hlc, seq).writes() => Err(READER.into()),
            _ => Ok(()),
        }
    }

    /// Why a chain record of `endpoint` at `hlc` and `seq` is refused, if it
    /// is: as [`Chain::allows`], and a writer writes entries alone (da-o5o6m).
    fn acts(&self, endpoint: &str, hlc: &str, seq: i64) -> std::result::Result<(), String> {
        self.allows(endpoint, hlc, seq)?;
        match self.member(endpoint) {
            Some(m) if m.role_at(hlc, seq) == Role::Writer => Err(WRITER.into()),
            _ => Ok(()),
        }
    }

    /// Why `endpoint` could not write its op at `hlc` and `seq`, reader or not.
    fn live(&self, endpoint: &str, hlc: &str, seq: i64) -> std::result::Result<(), String> {
        self.forked(endpoint, seq)?;
        match self.member(endpoint) {
            _ if !self.exists() => Ok(()),
            None => Err("not a member of the sync chain".into()),
            Some(Member {
                purged: Some(p), ..
            }) => Err(format!(
                "set aside: its endpoint was unjoined ({})",
                hlc_time(p)
            )),
            Some(
                m @ Member {
                    revoked: Some(r),
                    left,
                    ..
                },
            ) if m.revoked_at(hlc, seq) => Err(format!(
                "made after its endpoint {} ({})",
                if left.is_some() {
                    "left"
                } else {
                    "was expelled"
                },
                hlc_time(r)
            )),
            Some(_) => Ok(()),
        }
    }

    /// A reader's or writer's filter, if `endpoint` is filtered now.
    pub fn filter(&self, endpoint: &str) -> Option<&Filter> {
        let m = self.member(endpoint)?;
        m.filter.as_ref().filter(|_| !m.role().relays())
    }

    /// The chain the records held make, those ahead of the ops before them
    /// too ([`super::fold_ahead`]).
    pub(super) fn load(conn: &Connection) -> Result<Chain> {
        Self::load_where(conn, &format!("(applied = 1 OR {AHEAD})"))
    }

    /// The chain the records make whose endpoints' earlier ops are here too.
    pub(super) fn load_settled(conn: &Connection) -> Result<Chain> {
        Self::load_where(conn, "applied = 1")
    }

    /// The chain the records held make once those still waiting apply too:
    /// what tells a copy it is a filtered reader before the records before
    /// its admit — some filtered out — could ever arrive (da-u81u1).
    pub(super) fn load_with_waiting(conn: &Connection) -> Result<Chain> {
        Self::load_where(conn, "applied IN (0, 1)")
    }

    /// The chain this copy serves a peer by (da-91wab): the one it holds,
    /// with the records a clock behind their writers' holds back. Who gets a
    /// session and what it is sent are read from here; which ops apply, from
    /// [`Chain::load`] alone.
    pub(super) fn served(conn: &Connection) -> Result<Chain> {
        Ok(Self::fold_forked(Self::served_records(conn)?, forks(conn)?))
    }

    /// In no chain, the records a copy holds while it joins one (da-52vdj):
    /// a join across a sync floor brings the chain's records alone, which
    /// wait on the inviter's entry ops, and the copy is a member meanwhile.
    fn served_records(conn: &Connection) -> Result<Vec<Op>> {
        let joining = "SELECT 1 FROM sync_peers WHERE redeemed_at IS NOT NULL";
        match Self::load(conn)?.exists() || conn.prepare_cached(joining)?.exists([])? {
            true => Self::records(conn, "applied IN (0, 1)"),
            false => Ok(Vec::new()),
        }
    }

    /// The chain this copy serves by, with `lines`, the records of a
    /// dialer it has not heard of (da-2u95o): what the copy would hold once
    /// it had them, to admit the dialer by, and the records of them it read,
    /// each as its canonical op line, which need not be the line as sent.
    /// Each must be signed by its endpoint, as an op applied is, and the
    /// fold checks it as it does any record. Two kinds are not read. A
    /// genesis: this copy holds its chain's, and an earlier one would be the
    /// chain's first record and its writer the first member. And a record of
    /// an endpoint this copy holds as revoked: only that endpoint's own
    /// clock says it wrote it before the revoke, and this copy serves it no
    /// session it could send such a record in.
    pub(super) fn load_with(conn: &Connection, lines: &str) -> Result<(Chain, String)> {
        let mut ops = Self::served_records(conn)?;
        let forks = forks(conn)?;
        let held = Self::fold_forked(ops.clone(), forks.clone());
        let shown = lines.lines().filter_map(|line| {
            let op = Op::parse(line).ok()?;
            let out = held
                .member(&op.endpoint)
                .is_some_and(|m| m.revoked.is_some());
            let read = op.is_chain() && !out && op.effect["type"] != "genesis";
            (read && check_signature(line, &op).is_ok()).then_some(op)
        });
        let read: Vec<Op> = shown.collect();
        let lines: Vec<&str> = read.iter().map(|op| op.body.as_str()).collect();
        let lines = lines.join("\n");
        ops.extend(read);
        Ok((Self::fold_forked(ops, forks), lines))
    }

    fn load_where(conn: &Connection, applied: &str) -> Result<Chain> {
        Ok(Self::fold_forked(
            Self::records(conn, applied)?,
            forks(conn)?,
        ))
    }

    pub(super) fn records(conn: &Connection, applied: &str) -> Result<Vec<Op>> {
        let sql = format!("SELECT body FROM ops WHERE hid = ?1 AND {applied}");
        conn.prepare_cached(&sql)?
            .query_map(params![CHAIN_HID], |r| r.get::<_, String>(0))?
            .map(|b| Op::parse(&b?))
            .collect()
    }

    fn fold(ops: Vec<Op>) -> Chain {
        Self::fold_forked(ops, BTreeMap::new())
    }

    /// One pass over `ops`, sorted, onto this chain.
    fn fold_once(mut self, ops: &[Op]) -> Chain {
        for op in ops {
            let removes = self.removes(op);
            match self.step(op) {
                Err(why) => {
                    self.rejected.insert((op.endpoint.clone(), op.seq), why);
                }
                Ok(()) => self.removed(op, removes),
            }
            self.vault_key_saw(op);
        }
        self.assemble();
        self
    }

    /// Label each member whose label was not given (da-xijlw) with the least
    /// that tells it apart: its host; `user@` before it once the members
    /// hold more than one user name; its database's name after it where
    /// another member shares its host; and its short id after that where a
    /// label still reads like another's. A member in the chain is told apart
    /// from the others in it now: a revoked, reverted or departed one makes
    /// no label grow, or `user@` would stay on every label for a device long
    /// gone. A former member is told apart from those in it now, as if
    /// beside them: sharing a live member's host it takes its database's
    /// name, so the two read apart, and only a label someone GAVE may read
    /// like another's, as it always could. A label is read from the CHAIN,
    /// which every copy holding its records folds alike, and never from who
    /// is looking — so every copy shows a member by the same label, and the
    /// label grows when a new member would read like it.
    fn assemble(&mut self) {
        let ms = &self.members;
        let out = |m: &Member| m.revoked.is_some() || m.left.is_some() || m.purged.is_some();
        let among = |i: usize| (0..ms.len()).filter(move |&j| j != i && !out(&ms[j]));
        let users: BTreeSet<_> = ms
            .iter()
            .filter(|m| !out(m))
            .filter_map(|m| m.user.as_ref())
            .collect();
        let labels: Vec<String> = (0..ms.len())
            .map(|i| match (&ms[i], &ms[i].host) {
                (m, Some(host)) if m.auto => {
                    let host_shared = among(i).any(|j| ms[j].host.as_ref() == Some(host));
                    let user = m.user.as_deref().filter(|_| users.len() > 1);
                    assembled(user, host, m.db.as_deref().filter(|_| host_shared))
                }
                (m, _) => m.label.clone(),
            })
            .collect();
        let shown: Vec<String> = (0..ms.len())
            .map(
                |i| match ms[i].auto && among(i).any(|j| labels[j] == labels[i]) {
                    true => {
                        let id = format!(" {}", &ms[i].endpoint[..ms[i].endpoint.len().min(10)]);
                        fit(&labels[i], MAX_LABEL - id.len()) + &id
                    }
                    false => labels[i].clone(),
                },
            )
            .collect();
        for (m, label) in self.members.iter_mut().zip(shown) {
            m.label = label;
        }
    }

    /// Fold one op in, noting its record as taken when it is.
    fn step(&mut self, op: &Op) -> std::result::Result<(), String> {
        self.check(op)?;
        self.taken.insert(record_digest(&op.effect));
        Ok(())
    }

    fn check(&mut self, op: &Op) -> std::result::Result<(), String> {
        self.forked(&op.endpoint, op.seq)?;
        let r = &op.effect;
        let s = |k: &str| r[k].as_str().unwrap_or_default().to_string();
        let kind = s("type");
        if kind == "claim" {
            return self.take_claim(op); // before it is seen (da-tkbtu)
        }
        if kind == "admit" && s("via") == ACCOUNT {
            return self.admit_by_account(op); // before it is seen, as a claim
        }
        let d = record_digest(r);
        if !self.seen.insert(d) {
            return Err("a record already in the chain".into());
        }
        let admins = r["admins"].as_array().into_iter().flatten();
        let pieces = ["label", "user", "host", "db"].map(|k| &r[k]);
        for label in admins.map(|a| &a["label"]).chain(pieces) {
            if let Some(why) = label.as_str().and_then(label_problem) {
                return Err(why);
            }
        }
        if kind == "genesis" {
            if self.exists() {
                return Err("a second genesis".into());
            }
            let admins: Vec<Admin> = r["admins"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| Admin {
                    key: a["key"].as_str().unwrap_or_default().into(),
                    label: a["label"].as_str().unwrap_or_default().into(),
                    added: op.hlc.clone(),
                })
                .collect();
            if s("chain").is_empty() {
                return Err("a genesis names a chain id".into());
            }
            if !admins.is_empty() {
                approved(&admins, r, &d)?;
            }
            self.id = s("chain");
            self.admins = admins;
            return self.admit(
                &op.endpoint,
                &s("label"),
                &op.hlc,
                "genesis",
                Role::Member,
                None,
                false,
            );
        }
        if !self.exists() {
            return Err("no genesis before it".into());
        }
        if s("chain") != self.id {
            return Err("a record of another chain".into());
        }
        if let Some(w) = self.dissolved() {
            return Err(format!(
                "the sync chain was dissolved by a purge ({})",
                hlc_time(&w.hlc)
            ));
        }
        // A reader or a writer describes itself and leaves, and writes no
        // other record.
        let own = matches!(kind.as_str(), "describe" | "leave") && op.endpoint == s("endpoint");
        if kind == "leave" && !own {
            return Err("a copy leaves the chain only itself".into());
        }
        match own {
            true => self.live(&op.endpoint, &op.hlc, op.seq),
            false => self.acts(&op.endpoint, &op.hlc, op.seq),
        }
        .and_then(|()| self.late_for(op))
        .map_err(|why| format!("its writer is {why}"))?;
        if let Some(why) = self.bare(op) {
            return Err(format!("its writer is {why}"));
        }
        if kind == "admit" && s("via") == "standing" {
            return self.admit_standing(op);
        }
        if kind == "admit" {
            let via = s("via");
            let invite = self.invites.get_mut(&via).ok_or(UNKNOWN_INVITE)?;
            if invite.used {
                return Err("invite already used".into());
            }
            // Before it is used: the endpoint it names is admitted after.
            if let Some(why) = admits_other(invite.redeemer.as_deref(), &s("endpoint")) {
                return Err(why.into());
            }
            if sha256_hex(&s("secret")) != invite.secret_hash {
                return Err("not the invite's secret".into());
            }
            if expired(&op.hlc, &invite.expires) {
                return Err(format!("invite expired ({})", invite.expires));
            }
            invite.used = true;
            let (role, filter) = (invite.role, invite.filter.clone());
            return self.admit(
                &s("endpoint"),
                &s("label"),
                &op.hlc,
                &format!("invite {via}"),
                role,
                filter,
                false,
            );
        }
        // An endpoint describes itself and leaves unsigned, and a grant, an erased, an upgrade
        // or a revoke of a standing past its expiry (§4.2) is a message; anything else takes an admin, once there is one: its writer is a live
        // member already. A `vault_names` setting a vault's pin is an admin act, sealing it a message.
        let message = matches!(
            kind.as_str(),
            "grant" | "erased" | "upgrade" | "vault_key" | "vault_grant"
        ) || kind == "vault_names"
            && self.vault_names_is_vault(&s("key"), &s("store"))
            || kind == "revoke_standing" && self.ends_expired(op);
        if !own {
            self.agent_refuses(op, &kind, message)?;
        }
        if !self.is_open() && !own && !message {
            approved(&self.admins, r, &d)?;
        }
        match kind.as_str() {
            "describe" => {
                // A describe written before da-lfsei is `{device: <id>,
                // client: cli|web}`, and a chain record is permanent.
                let (client, kind) = match r.get("device") {
                    Some(device) => (device, &r["client"]),
                    None => (&r["client"], &r["kind"]),
                };
                let kind_ok = match kind {
                    Value::Null => true,
                    Value::String(k) => k == "cli" || k == "web",
                    _ => false,
                };
                let client_ok = match client {
                    Value::Null => true,
                    Value::String(c) => is_client_id(c),
                    _ => false,
                };
                if !kind_ok {
                    return Err("a describe's kind is cli or web".into());
                }
                if !client_ok {
                    return Err("a describe's client is not a client id".into());
                }
                // Its own post-quantum key, which it signs with from here
                // on, this record first (da-mc16v).
                let published_pq = own && !r["sig_pq_key"].is_null();
                if published_pq && op.sig_pq.is_none() {
                    return Err("a post-quantum key published without its signature".into());
                }
                let m = self
                    .members
                    .iter_mut()
                    .find(|m| m.endpoint == s("endpoint"))
                    .ok_or("not a member")?;
                let piece = |k: &str| r[k].as_str().filter(|p| !p.is_empty()).map(Into::into);
                m.label = s("label");
                m.client = client.as_str().map(Into::into);
                m.kind = kind.as_str().map(Into::into);
                (m.user, m.host, m.db) = (piece("user"), piece("host"), piece("db"));
                m.auto = r["auto"] == true && m.host.is_some();
                m.vault = r.get("vault").map(super::vault::vault_said);
                if own {
                    (m.device, m.claimed) = (bound_device(r), false);
                    if published_pq {
                        m.pq_from = Some(m.pq_from.map_or(op.seq, |f| f.min(op.seq)));
                    }
                }
                m.last_act = op.hlc.clone();
                Ok(())
            }
            "invite" => {
                let role = role_of(&r["caps"]["role"])?;
                let filter = Filter::parse(&r["caps"], role)?;
                self.invites.insert(
                    s("invite_id"),
                    Invite {
                        secret_hash: s("secret_hash"),
                        expires: s("expires"),
                        used: false,
                        role,
                        filter,
                        redeemer: r["redeemer"].as_str().map(Into::into),
                        person: person_of(&r["caps"]).map(Into::into),
                    },
                );
                Ok(())
            }
            "grant" => {
                if let Some(why) = unread_seal(r, "grant") {
                    return Err(why);
                }
                let (to, eph) = (s("to"), s("eph"));
                if unhex::<32>(&to).is_none() || unhex::<32>(&eph).is_none() {
                    return Err("a grant names a device key and an ephemeral key".into());
                }
                self.grants.push(Grant {
                    to,
                    eph,
                    sealed: s("sealed"),
                    hlc: op.hlc.clone(),
                    by: op.endpoint.clone(),
                    expires: r["expires"].as_str().map(String::from),
                    own: r["own_eph"]
                        .as_str()
                        .zip(r["own_sealed"].as_str())
                        .map(|(e, s)| (e.to_string(), s.to_string())),
                });
                Ok(())
            }
            "pin" | "upgrade" => {
                let version = Some(s(if kind == "pin" { "version" } else { "datum" }))
                    .filter(|v| !v.is_empty());
                if kind == "pin"
                    && version
                        .as_deref()
                        .is_some_and(|v| version_parts(v).is_none())
                {
                    return Err("a pin is a version, 3.<minor> or 3.<minor>.<height>".into());
                }
                let asked = Asked {
                    version,
                    hlc: op.hlc.clone(),
                    by: op.endpoint.clone(),
                };
                match kind.as_str() {
                    "pin" => self.pin = asked.version.is_some().then_some(asked),
                    _ => self.upgrade = Some(asked),
                }
                Ok(())
            }
            "role" => {
                let role = role_of(&r["role"])?;
                let filter = Filter::parse(r, role)?;
                // A role neither grants an agent scope nor takes it, nor
                // raises or widens it past its standing (da-10145).
                let (e, seq) = (s("endpoint"), cut(r)?);
                let last = self.member(&e).and_then(|m| m.roles.last());
                let any_entry = self.agents.contains_key(&e) && last.is_some_and(|s| s.any_entry);
                let (role, filter) = self.agent_bound(&e, role, filter, any_entry);
                let m = self
                    .members
                    .iter_mut()
                    .find(|m| m.endpoint == e)
                    .ok_or("not a member")?;
                m.roles.push(Step {
                    hlc: op.hlc.clone(),
                    seq,
                    role,
                    filter: filter.clone(),
                    any_entry,
                });
                m.filter = filter;
                m.last_act = op.hlc.clone();
                // A member taken below member ends every grant it gave, once
                // the record is taken.
                if role != Role::Member && !self.agents.contains_key(&e) {
                    self.end_grants(&e, &op.hlc);
                }
                Ok(())
            }
            "leave" => {
                let m = self
                    .members
                    .iter_mut()
                    .find(|m| m.endpoint == op.endpoint)
                    .ok_or("not a member")?;
                m.left = Some(op.hlc.clone());
                // Its writer's own op, so it stands to its own seq: an op
                // signed past it is refused whatever HLC it gives (da-3eomk).
                m.revoke(&op.hlc, Some(op.seq));
                m.last_act = op.hlc.clone();
                self.end_grants(&op.endpoint, &op.hlc);
                Ok(())
            }
            "standing" => self.take_standing(op),
            "vault_key" => self.take_vault_key(op),
            "vault_names" => self.take_vault_names(op),
            "vault_grant" => self.take_vault_grant(op),
            "revoke_standing" => self.revoke_standing(op),
            "revoke" => {
                let seq = cut(r)?;
                let m = self
                    .members
                    .iter_mut()
                    .find(|m| m.endpoint == s("endpoint"))
                    .ok_or("not a member")?;
                m.revoke(&op.hlc, seq);
                m.last_act = op.hlc.clone();
                self.end_grants(&s("endpoint"), &op.hlc);
                Ok(())
            }
            "purge" | "unpurge" => {
                if s("endpoint") == op.endpoint {
                    return Err("a copy does not unjoin itself".into());
                }
                let m = self
                    .members
                    .iter_mut()
                    .find(|m| m.endpoint == s("endpoint"))
                    .ok_or("not a member")?;
                if kind == "unpurge" {
                    if let Some(why) = m.unpurge_refused() {
                        return Err(why.into());
                    }
                    m.purged = None;
                } else if m.purged.is_some() {
                    return Err("already unjoined".into());
                } else {
                    (m.purged, m.purged_seq) = (Some(op.hlc.clone()), cut(r).unwrap_or(None));
                    m.revoke(&op.hlc, None);
                }
                m.last_act = op.hlc.clone();
                self.end_grants(&s("endpoint"), &op.hlc);
                Ok(())
            }
            "erase" | "erased" => {
                let seq = cut(r)?;
                if s("endpoint") == op.endpoint {
                    return Err("a copy does not wipe itself: it leaves".into());
                }
                let m = self
                    .members
                    .iter_mut()
                    .find(|m| m.endpoint == s("endpoint"))
                    .ok_or("not a member")?;
                match (kind == "erase", &m.erase, &m.erased) {
                    (true, Some(_), _) => return Err("ordered to delete its copy already".into()),
                    (true, None, _) => {
                        m.erase = Some(op.hlc.clone());
                        m.revoke(&op.hlc, seq);
                        m.last_act = op.hlc.clone();
                        self.end_grants(&s("endpoint"), &op.hlc);
                    }
                    (false, None, _) => return Err("not ordered to delete its copy".into()),
                    (false, _, Some(_)) => return Err("its copy is deleted already".into()),
                    (false, _, None) => m.erased = Some(op.hlc.clone()),
                }
                Ok(())
            }
            "wipe" => {
                let all = match s("scope").as_str() {
                    "data" => false,
                    "all" => true,
                    other => return Err(format!("a purge's scope is data or all, not '{other}'")),
                };
                self.wipes.push(Wipe {
                    hlc: op.hlc.clone(),
                    all,
                    by: op.endpoint.clone(),
                    restore: r["restore"].as_bool().unwrap_or(false),
                });
                Ok(())
            }
            "add_admin" => {
                let key = s("key");
                AdminKey::parse(&key)?;
                if self.admins.iter().any(|a| a.key == key) {
                    return Err("already an admin".into());
                }
                self.removed_admins.retain(|a| a.key != key);
                self.admins.push(Admin {
                    key,
                    label: s("label"),
                    added: op.hlc.clone(),
                });
                Ok(())
            }
            "remove_admin" => {
                let at = self
                    .admins
                    .iter()
                    .position(|a| a.key == s("key"))
                    .ok_or("not an admin")?;
                if self.admins.len() == 1 {
                    if r["unlock"] != Value::Bool(true) {
                        return Err("the last admin is removed only by an unlock".into());
                    }
                    self.unlocks
                        .push((self.admins[at].label.clone(), op.hlc.clone()));
                }
                self.removed_admins.push(self.admins.remove(at));
                Ok(())
            }
            other => Err(format!("unknown chain record '{other}'")),
        }
    }
}

/// `r`, whose digest is `d`, approved by one of `admins`: signed alone, or
/// in a [`batch`] that names it.
pub(super) fn approved(
    admins: &[Admin],
    r: &Value,
    d: &[u8; 32],
) -> std::result::Result<(), String> {
    let sig = r["sig"].as_str().unwrap_or_default();
    let Some(batch) = r.get("batch") else {
        return admin_signed(admins, d, sig);
    };
    let names = batch.as_array().is_some_and(|b| b.contains(&hex(d).into()));
    if !names {
        return Err("a batch's approval that does not name this record".into());
    }
    admin_signed(admins, &digest(batch), sig)
}

/// Signed by one of `admins`, or why not.
fn admin_signed(admins: &[Admin], digest: &[u8; 32], sig: &str) -> std::result::Result<(), String> {
    let mut why = Vec::new();
    for a in admins {
        match AdminKey::parse(&a.key).and_then(|k| k.verify(digest, sig)) {
            Ok(()) => return Ok(()),
            Err(e) => why.push(e),
        }
    }
    why.dedup();
    Err(format!("not signed by an admin: {}", why.join("; ")))
}

// ─── Notices: the loud warning (local, never synced) ────────────────────────

/// Note every member and admin not noted yet — this copy's own endpoint
/// aside. `quiet` notes them as seen: an act done here, by the person here.
pub(super) fn note(conn: &Connection, chain: &Chain, quiet: bool) -> Result<()> {
    let mine = endpoint(conn)?.id;
    // What came before this copy's admission is history it joined into, not
    // news (da-o9xdd, da_431qgzkr): kept, acknowledged. Until its admission
    // applies it notes nothing, so nothing after it is taken for history.
    let Some(joined) = chain.member(&mine).map(|m| m.admitted.as_str()) else {
        return Ok(());
    };
    let mut stmt = conn.prepare_cached(
        "INSERT OR IGNORE INTO sync_notices (subject, kind, label, at, via, announced, acked)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
    )?;
    for m in chain.members.iter().filter(|m| m.endpoint != mine) {
        let found = m.admitted.as_str() < joined;
        stmt.execute(params![
            m.endpoint,
            if found { "member" } else { "endpoint" },
            m.label,
            hlc_time(&m.admitted),
            m.via,
            quiet || found || m.returned
        ])?;
        // A rejoin vouches for what it brings, as an admission does: told
        // once per re-admission (da-j8c4l).
        if let Some(at) = &m.rejoined {
            stmt.execute(params![
                format!("rejoin:{}:{at}", m.endpoint),
                "rejoin",
                m.label,
                hlc_time(at),
                m.via,
                quiet || at.as_str() < joined
            ])?;
        }
    }
    // An admin added before this copy was admitted it found on joining as it
    // does an unlock: no ⚠ (da-odmuvu3l).
    for a in &chain.admins {
        let found = a.added.as_str() < joined;
        stmt.execute(params![
            a.key,
            "admin",
            a.label,
            hlc_time(&a.added),
            "admin",
            quiet || found
        ])?;
    }
    // An unlock stays until acknowledged on the copy that did it too: every
    // copy a member at it may have relied on the lock (da-aam46). One from
    // before this copy was admitted it could not have: found on joining,
    // kept in the chain's history and no ⚠ (da-jld21).
    for (label, hlc) in &chain.unlocks {
        let found = hlc.as_str() < joined;
        conn.execute(
            "INSERT OR IGNORE INTO sync_notices (subject, kind, label, at, via, announced, acked)
             VALUES (?1, 'unlock', ?2, ?3, 'unlock', ?4, ?5)",
            params![
                format!("unlock:{hlc}"),
                label,
                hlc_time(hlc),
                quiet || found,
                found
            ],
        )?;
    }
    Ok(())
}

/// [`Db::sync_purge_preview`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PurgePreview {
    pub created: usize,
    pub edited: usize,
    pub deleted: usize,
    /// The specs and other definitions it made or changed, which go too.
    pub defined: usize,
    /// When its first and last ops were made, RFC 3339.
    pub first: Option<String>,
    pub last: Option<String>,
}

/// A notice not yet acknowledged.
#[derive(Debug, Clone)]
pub struct Notice {
    pub subject: String,
    /// `endpoint`, `member` (one found on joining: history, never shown), `rejoin`, `admin`,
    /// `unlock`, `wipe`, `refused` (an endpoint whose ops the chain
    /// refused, `refused:<endpoint>`, `via` saying why; gone once it allows
    /// them, da-0c2ne), or [`TWO_PLACES`] (an agent's code, `label`, whose
    /// copy replaced at `at` was in use at `via`, da-wtdw8).
    pub kind: String,
    pub label: String,
    pub at: String,
    pub via: String,
}

impl Notice {
    /// What `datum sync chain ack` takes to acknowledge it: `unlock`, or
    /// the id its line shows.
    pub fn who(&self) -> &str {
        match self.kind.as_str() {
            "unlock" => "unlock",
            "wipe" => &self.subject,
            // An old copy in use after a restore retired it (da-wtdw8), a notice from before sessions.
            "two_places" => &self.label,
            _ => {
                let id = self.endpoint().unwrap_or(&self.subject);
                &id[..id.len().min(18)]
            }
        }
    }

    /// The device it is about.
    pub fn endpoint(&self) -> Option<&str> {
        match self.kind.as_str() {
            "endpoint" => Some(&self.subject),
            "rejoin" => self.subject.split(':').nth(1),
            "refused" | "unwritten" => self.subject.split_once(':').map(|(_, e)| e),
            _ => None,
        }
    }
}

// ─── The chain on a Db ──────────────────────────────────────────────────────

/// A copy's chain gone: its ops and the chain's local records (notices, a
/// filtered reader's marks, the records folded ahead). Every entry stays.
fn forget_chain(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "DELETE FROM ops; DELETE FROM purge_floors; DELETE FROM sync_forks;
         DELETE FROM sync_notices; DELETE FROM sync_caught_up;
         DELETE FROM _meta WHERE key = 'sync_records_ahead';",
    )?;
    Ok(())
}

/// [`Db::sync_chain_leave`] in the caller's transaction: the chain, its ops
/// and peers gone, and a new endpoint key. `db restore --hard` too
/// (da-95y4o), whose rows the old ops would fold back on every peer.
pub(crate) fn leave(conn: &Connection) -> Result<()> {
    forget_chain(conn)?;
    conn.execute_batch("DELETE FROM sync_peers; UPDATE sync_local SET endpoint_secret = '';")?;
    endpoint(conn)?;
    Ok(())
}

impl Db {
    /// The chain this copy holds (`exists()` is false with none).
    pub fn sync_chain(&self) -> Result<Chain> {
        Chain::load(&self.conn)
    }

    /// This copy's endpoint id.
    pub fn sync_endpoint_id(&self) -> Result<String> {
        Ok(endpoint(&self.conn)?.id)
    }

    /// The chain's records as this copy holds them, one op line each: what
    /// it shows a member that has not heard it joined (da-2u95o), and what
    /// crosses a sync floor (da-52vdj). Those waiting on an entry op this
    /// copy lacks go too, as [`Chain::served`] reads them: a copy that
    /// joined across a floor holds the chain's records only so.
    pub fn sync_chain_records(&self) -> Result<Vec<String>> {
        let ops = Chain::records(&self.conn, "applied IN (0, 1)")?;
        Ok(ops.into_iter().map(|op| op.body).collect())
    }

    /// The chain as this copy serves it, and a person is shown it
    /// ([`Chain::served`]): with the records that wait on an entry op it
    /// lacks, a member admitted across a sync floor among them, which it
    /// hears of before any of that member's ops can apply; and, in no chain
    /// yet, the one a join across a floor brought the records of alone, of
    /// which this copy is a member at once (da-52vdj).
    pub fn sync_chain_served(&self) -> Result<Chain> {
        Chain::served(&self.conn)
    }

    /// Hold the chain's records a peer across a sync floor sent (da-52vdj),
    /// as any received op is held: folded at once ([`super::fold_ahead`]).
    /// Only chain records are held; any other line is dropped, so no
    /// entry op crosses a floor.
    pub fn sync_hold_records(&self, lines: &str) -> Result<()> {
        let records: Vec<&str> = lines
            .lines()
            .filter(|l| Op::parse(l).is_ok_and(|op| op.is_chain()))
            .collect();
        if !records.is_empty() {
            self.sync_apply(&records.join("\n"))?;
        }
        Ok(())
    }

    /// Write a chain record as an op of this copy's, and refuse it, writing
    /// nothing, when the chain would not take it. `quiet`: see [`note`].
    pub fn sync_chain_write(&self, record: Value, quiet: bool) -> Result<()> {
        // A record changes the chain the entries fold under: what it
        // refolds is its write.
        let s = self.write_with(|tx| {
            super::debug::refuse(tx)?;
            // A copy that starts a chain gives up any join it was making
            // (da-38eye): left later, it is joining nothing. Holding another
            // endpoint's ops — piped in, or its own old key's — it starts
            // afresh as a leaving copy does, and signs every entry again as
            // its own baseline (da-1flih): a joiner would apply those ops or
            // refuse them by where an apply cut fell.
            if record["type"] == "genesis" {
                tx.execute("UPDATE sync_peers SET redeemed_at = NULL", [])?;
                let foreign =
                    "SELECT 1 FROM ops WHERE endpoint != ?1 AND hid != ?2 AND applied != 3";
                if tx
                    .prepare(foreign)?
                    .exists(params![endpoint(tx)?.id, CHAIN_HID])?
                {
                    leave(tx)?;
                    sign_uncovered(tx)?;
                }
            }
            let ep = endpoint(tx)?;
            let claim = record["type"] == "claim";
            let was = (record["type"] == "remove_admin")
                .then(|| Chain::load(tx))
                .transpose()?;
            let seq = push(tx, &ep, (CHAIN_HID, CHAIN_HID, None), "chain", record)?;
            let chain = Chain::load(tx)?;
            // A joiner's own claim, to a chain it holds none of yet (da-tkbtu).
            let joining = claim && !chain.exists();
            if let Some(why) = chain.rejected.get(&(ep.id, seq)).filter(|_| !joining) {
                return Err(DatumError::ChainRefused(why.clone()));
            }
            if let Some(why) = was.and_then(|was| chain.brings_back(&was)) {
                return Err(DatumError::Other(why));
            }
            let mut s = ApplySummary::default();
            reconsider(tx, &chain, &mut s)?;
            settle(tx, &mut s)?;
            note(tx, &chain, quiet)?;
            relabel_conflicts(tx)?;
            Ok(s)
        })?;
        if s.wiped {
            self.after_wipe()?;
        }
        Ok(())
    }

    /// What a purge of `endpoint` sets aside (da-ry11c): of its ops applied
    /// now — not those a revoke already refused — the entries it created (a
    /// baseline is one it brought), else deleted, else edited, one count per
    /// entry, specs and the other definitions counted apart; and when its
    /// first and last entry ops were made.
    pub fn sync_purge_preview(&self, endpoint: &str) -> Result<PurgePreview> {
        let mut kinds: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut defined = BTreeSet::new();
        let mut out = PurgePreview::default();
        let mut stmt = self.conn.prepare(
            "SELECT hid, kind, hlc, slug FROM ops WHERE endpoint = ?1 AND hid != ?2 AND applied = 1",
        )?;
        let rows = stmt.query_map(params![endpoint, CHAIN_HID], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            let (hid, kind, hlc, slug) = row?;
            let field = slug.split(':').next().unwrap_or_default();
            if crate::db::is_meta_field(field) {
                defined.insert(hid);
                continue;
            }
            kinds.entry(hid).or_default().insert(kind);
            let at = hlc_time(&hlc).to_string();
            if out.first.as_ref().is_none_or(|f| at < *f) {
                out.first = Some(at.clone());
            }
            if out.last.as_ref().is_none_or(|l| at > *l) {
                out.last = Some(at);
            }
        }
        out.defined = defined.len();
        for k in kinds.values() {
            match () {
                _ if k.contains("create") || k.contains("baseline") => out.created += 1,
                _ if k.contains("delete") => out.deleted += 1,
                _ => out.edited += 1,
            }
        }
        Ok(out)
    }

    /// This copy's client id: one per data directory, shared by its dbs.
    pub fn sync_client_id(&self) -> Result<String> {
        endpoint(&self.conn)?;
        Ok(self
            .conn
            .query_row("SELECT client_id FROM sync_local", [], |r| r.get(0))?)
    }

    /// Write this copy's own `describe`: unsigned, as only an endpoint
    /// describing itself may be. It says the user and host it runs as and
    /// its database's name; with no `label`, its label is assembled from
    /// those (da-xijlw), and the record's `label` is all of them, for a copy
    /// before that to show.
    /// A `describe`'s user, host and database name: each is printed on
    /// every member, so each within a label's rules.
    fn describe_pieces(
        &self,
        user: Option<&str>,
        host: &str,
    ) -> (Option<String>, String, Option<String>) {
        let db = self.path().and_then(|p| p.file_stem());
        let db = db.map(|s| fit(&s.to_string_lossy(), MAX_LABEL));
        (user.map(|u| fit(u, MAX_LABEL)), fit(host, MAX_LABEL), db)
    }

    /// The label a copy in no chain is given by the chain its first share
    /// starts, read without making it (da-l341o): its `describe` with no
    /// label, assembled as a chain of one member folds it.
    pub fn sync_label_alone(&self, user: Option<&str>, host: &str) -> String {
        let (user, host, db) = self.describe_pieces(user, host);
        let me = Member {
            auto: true,
            user,
            host: Some(host),
            db,
            ..Default::default()
        };
        let mut chain = Chain {
            members: vec![me],
            ..Default::default()
        };
        chain.assemble();
        chain.members.remove(0).label
    }

    pub fn sync_describe_self(
        &self,
        label: Option<&str>,
        kind: &str,
        user: Option<&str>,
        host: &str,
    ) -> Result<()> {
        if self.sync_describe_keeps(label, kind, user, host)? {
            return Ok(());
        }
        let (user, host, db) = self.describe_pieces(user, host);
        let (user, host) = (user.as_deref(), host.as_str());
        let (chain, me) = (self.sync_chain()?.id, self.sync_endpoint_id()?);
        let mut record = json!({
            "type": "describe", "chain": chain,
            "endpoint": me, "client": self.sync_client_id()?,
            "label": label.map_or_else(|| assembled(user, host, db.as_deref()), String::from),
            "auto": label.is_none(), "kind": kind, "user": user, "host": host, "db": db,
            "created": system_timestamp().to_rfc3339(), "vault": self.vault_described()?,
        });
        if let Some(secret) = device_secret() {
            let (key, sig) = bind_device(&secret, &chain, &me);
            (record["device_key"], record["device_sig"]) = (key.into(), sig.into());
        }
        self.sync_chain_write(record, true)
    }

    /// Redeem an invite for `endpoint`, which `holds` that many entries:
    /// write its `admit`, or say why not. A reader invite refuses a redeemer
    /// with entries of its own, which as a reader it could never send and
    /// its fold would hide (da-tti3w). A secret that is a [`standing_proof`]
    /// admits by its device's standing admission instead (da-zkwiu).
    pub fn sync_admit(&self, endpoint: &str, label: &str, secret: &str, holds: u64) -> Result<()> {
        if let Some(proof) = secret.strip_prefix(STANDING) {
            return self.sync_admit_standing(endpoint, label, proof, holds);
        }
        let (secret, carried) = carried_invite(secret);
        // Refused before its invite is written (da-3bkpl); one held already,
        // the fold refuses the admit.
        if let Some(why) = carried
            .as_ref()
            .and_then(|r| admits_other(r["redeemer"].as_str(), endpoint))
        {
            return Err(DatumError::Other(why.into()));
        }
        let mut chain = self.sync_chain()?;
        let hash = sha256_hex(secret);
        // An invite the redeemer's account signed (da-nf1p4), new here: this
        // member writes it, which the chain takes only as an admin's.
        let lacks = !chain.invites.values().any(|i| i.secret_hash == hash);
        let invites = |r: &Value| r["type"] == "invite" && r["secret_hash"] == hash.as_str();
        if let Some(r) = carried.filter(|r| lacks && invites(r)) {
            self.sync_chain_write(r, true)
                .map_err(|e| DatumError::Other(format!("the invite {label} brought: {e}")))?;
            chain = self.sync_chain()?;
        }
        let (id, invite) = chain
            .invites
            .iter()
            .find(|(_, i)| i.secret_hash == hash)
            .ok_or_else(|| DatumError::Refused(Refusal::UnknownInvite, UNKNOWN_INVITE.into()))?;
        if invite.used {
            let why = "invite already used".into();
            return Err(DatumError::Refused(Refusal::InviteUsed, why));
        }
        if invite.expires <= system_timestamp().to_rfc3339_secs() {
            let why = format!("invite expired ({})", invite.expires);
            return Err(DatumError::Refused(Refusal::InviteExpired, why));
        }
        reader_holds(invite.role, label, holds)?;
        let record = json!({
            "type": "admit", "chain": chain.id, "endpoint": endpoint, "label": label,
            "via": id, "secret": secret, "created": system_timestamp().to_rfc3339(),
        });
        self.sync_chain_write(record, false)
    }

    /// Leave this copy's chain, whatever it holds (da-j8c4l): it forgets the
    /// chain and its peers, and keeps every entry — its own and those it
    /// received — with their integrity warnings. Its ops go, so it takes a
    /// new endpoint key: numbering its ops from one again under the old key
    /// would read, to a copy holding the old ones, as a second copy signing
    /// with it. The next sync signs every entry again as a baseline, so a
    /// later invite from it starts a new chain vouching for all it holds,
    /// and a later join enters another chain the same way. Its pause and
    /// client stay (`sync_local`).
    pub fn sync_chain_leave(&self) -> Result<()> {
        if !self.sync_chain()?.exists() {
            return Err(DatumError::Other("this copy is in no sync chain".into()));
        }
        self.write_with(leave)
    }

    /// Tell this copy's chain it leaves (da-dsob1): sign its departure,
    /// unless it has, and say which members hold it — each whose last
    /// session ended holding every op this copy signed, the departure its
    /// last, as a copy that signed it writes nothing more. Only a member
    /// that relays counts while there is one, since a reader or a writer
    /// relays nothing. None: there is no one to tell — no other live member, or
    /// this copy is revoked, and no member would take its record.
    pub fn sync_depart(&self) -> Result<Option<Vec<String>>> {
        let chain = self.sync_chain()?;
        let me = self.sync_endpoint_id()?;
        let Some(mine) = chain.member(&me) else {
            return Ok(None);
        };
        let others: Vec<&Member> = chain
            .members
            .iter()
            .filter(|m| m.endpoint != me && m.revoked.is_none())
            .collect();
        let relays = others.iter().any(|m| m.role().relays());
        let tell = others.iter().filter(|m| !relays || m.role().relays());
        if others.is_empty() || mine.left.is_none() && mine.revoked.is_some() {
            return Ok(None);
        }
        if mine.left.is_none() {
            let record = json!({
                "type": "leave", "chain": chain.id, "endpoint": me,
                "created": system_timestamp().to_rfc3339(),
            });
            self.sync_chain_write(record, true)?;
        }
        let (_, head) = super::own_head(&self.conn)?;
        let mut held = self.conn.prepare(
            "SELECT 1 FROM sync_peers WHERE endpoint_id = ?1
               AND json_extract(last_vector, ?2) >= ?3",
        )?;
        let mut out = Vec::new();
        for m in tell {
            if held.exists(params![m.endpoint, format!("$.\"{me}\""), head])? {
                out.push(m.label.clone());
            }
        }
        Ok(Some(out))
    }

    /// Leave this copy's chain to join another's (da-h7pnc), or with
    /// `dry_run` only say whether it may: when it is the chain's one live
    /// member and holds no op of another endpoint's, so nothing of anyone
    /// else's goes with it — a chain whose other members were revoked still
    /// holds their data (da-mepav). Unlike [`Db::sync_chain_leave`] it keeps
    /// its key, which the chain it joins has just admitted, and `sync_peers`,
    /// where the member that admitted it is recorded.
    pub fn sync_chain_leave_alone(&self, dry_run: bool) -> Result<()> {
        let chain = self.sync_chain()?;
        let me = self.sync_endpoint_id()?;
        let others = chain
            .members
            .iter()
            .filter(|m| m.revoked.is_none() && m.endpoint != me)
            .count();
        let theirs = self
            .conn
            .prepare("SELECT 1 FROM ops WHERE endpoint != ?1")?
            .exists(params![me])?;
        let why = match (others, theirs) {
            _ if !chain.exists() => Some("this copy is in no sync chain".to_string()),
            // A purge dissolved it (da-qzrj9): nothing of anyone's is left.
            _ if chain.dissolved().is_some() => None,
            (0, false) => None,
            (0, true) => Some(format!(
                "this copy holds other copies' data from sync chain {}",
                chain.id
            )),
            (n, _) => Some(format!("sync chain {} has {n} other member(s)", chain.id)),
        };
        if let Some(why) = why {
            return Err(DatumError::Other(format!(
                "{why}; only a copy holding nothing but its own data leaves its chain to join \
                 another (`datum sync chain leave` first, keeping every entry)"
            )));
        }
        if dry_run {
            return Ok(());
        }
        self.write_with(forget_chain)
    }

    /// The members this copy carries an order to delete their copy to
    /// (da-n0uj1.6): each the chain ordered to and not yet heard to have
    /// obeyed, while this copy is a live member that writes, and so can
    /// record the answer. `sync run` and `datum sync` dial them as members.
    pub fn sync_wiping(&self) -> Result<Vec<String>> {
        let chain = self.sync_chain()?;
        let me = self.sync_endpoint_id()?;
        let writes = chain
            .member(&me)
            .is_some_and(|m| m.revoked.is_none() && m.role() == Role::Member);
        Ok(chain
            .members
            .iter()
            .filter(|m| writes && m.erase.is_some() && m.erased.is_none())
            .map(|m| m.endpoint.clone())
            .collect())
    }

    /// The order to carry to `peer`, if this copy carries one: the chain's
    /// records, which the copy checks as it checks any.
    pub fn sync_wipe_order(&self, peer: &str) -> Result<Option<Vec<String>>> {
        match self.sync_wiping()?.iter().any(|e| e == peer) {
            true => Ok(Some(self.sync_chain_records()?)),
            false => Ok(None),
        }
    }

    /// Carry out an order to delete this copy, if `records`, a member's
    /// chain records, hold one this copy's own fold takes: each signed by
    /// its endpoint, its writer a live member then, an admin's signature in
    /// a locked chain, and no re-admission since. Then it deletes all it
    /// holds as `db purge` does: its file rewritten with none of the old
    /// pages, its pre-migration snapshots and queued changes gone, and so in
    /// no chain, with a new key. What it says of it comes back; none when
    /// the records hold no such order.
    pub fn sync_wipe_obey(&self, records: &[String]) -> Result<Option<String>> {
        let (chain, _) = Chain::load_with(&self.conn, &records.join("\n"))?;
        let me = self.sync_endpoint_id()?;
        let Some(at) = chain.member(&me).and_then(|m| m.erase.clone()) else {
            return Ok(None);
        };
        let snapshots = self
            .path()
            .map(crate::migrations::pre_migration_backups)
            .unwrap_or_default();
        let (_, queued) = self.spool_discard_after(|| self.force_recreate_schema())?;
        let mut said = format!(
            "deleted its copy of this database, as sync chain {} ordered ({})",
            chain.id,
            hlc_time(&at)
        );
        if queued > 0 {
            said += &format!(", and {queued} queued change(s), never written");
        }
        for snapshot in snapshots {
            if let Err(e) = std::fs::remove_file(&snapshot) {
                said += &format!("; {} is not removed: {e}", snapshot.display());
            }
        }
        Ok(Some(said))
    }

    /// `peer` said it obeyed its order: record it, so no member carries it on.
    pub fn sync_wipe_obeyed(&self, peer: &str) -> Result<()> {
        if !self.sync_wiping()?.iter().any(|e| e == peer) {
            return Ok(());
        }
        let record = json!({
            "type": "erased", "chain": self.sync_chain()?.id, "endpoint": peer,
            "created": system_timestamp().to_rfc3339(),
        });
        self.sync_chain_write(record, true)
    }

    /// Notices not yet printed.
    pub fn sync_notices_unannounced(&self) -> Result<Vec<Notice>> {
        self.sync_notices("announced = 0")
    }

    /// Mark a notice printed.
    pub fn sync_notice_announced(&self, notice: &Notice) -> Result<()> {
        self.conn.execute(
            "UPDATE sync_notices SET announced = 1 WHERE subject = ?1",
            params![notice.subject],
        )?;
        Ok(())
    }

    /// Notices not yet acknowledged (`datum sync check`).
    pub fn sync_notices_unacked(&self) -> Result<Vec<Notice>> {
        self.sync_notices("acked = 0")
    }

    /// A `member` row, one found on joining, is history and never shown: an
    /// older build left them unacknowledged (da_431qgzkr).
    fn sync_notices(&self, filter: &str) -> Result<Vec<Notice>> {
        let rows = self
            .conn
            .prepare(&format!(
                "SELECT subject, kind, label, at, via FROM sync_notices
                 WHERE {filter} AND kind != 'member' ORDER BY at"
            ))?
            .query_map([], |r| {
                Ok(Notice {
                    subject: r.get(0)?,
                    kind: r.get(1)?,
                    label: r.get(2)?,
                    at: r.get(3)?,
                    via: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// `datum sync chain ack <who>`: acknowledge the notices of an endpoint
    /// or an admin key — by label, or by at least [`MIN_PREFIX`] characters
    /// of its id (`ed25519:ab…` or `ab…`), naming one subject — or every
    /// unlock (`unlock`). How many notices it settled.
    pub fn sync_ack(&self, who: &str) -> Result<usize> {
        let prefix = |id: &str| who.len() >= MIN_PREFIX && id.starts_with(who);
        // `unlock` is a word of its own: it names no member or admin that
        // happens to carry that label.
        let named = |n: &Notice| match who {
            "unlock" => n.who() == who,
            _ => n.label == who,
        };
        let hits: Vec<Notice> = self
            .sync_notices_unacked()?
            .into_iter()
            .filter(|n| {
                named(n)
                    || who != "unlock"
                        && (prefix(&n.subject)
                            || n.subject.split_once(':').is_some_and(|(_, k)| prefix(k)))
            })
            .collect();
        let subjects: BTreeSet<&str> = hits.iter().map(|n| n.subject.as_str()).collect();
        // A rejoin's (`rejoin:<id>:<hlc>`) or a refusal's subject names its endpoint.
        fn whose(s: &str) -> &str {
            ["rejoin:", "refused:", "unwritten:"]
                .into_iter()
                .find_map(|p| s.strip_prefix(p))
                .map_or(s, |r| r.split(':').next().unwrap_or(r))
        }
        let named_ids: BTreeSet<&str> = subjects.iter().map(|s| whose(s)).collect();
        if named_ids.len() > 1 && !hits.iter().all(named) {
            return Err(DatumError::Other(format!(
                "{who} names {} subjects; give more of the id",
                named_ids.len()
            )));
        }
        let mut settled = 0;
        for subject in subjects {
            settled += self.conn.execute(
                "UPDATE sync_notices SET acked = 1, announced = 1 WHERE subject = ?1",
                params![subject],
            )?;
        }
        Ok(settled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_login_code_is_sixteen_hex_characters_in_groups_of_four() {
        let id = "8a88e3dd7409f1952b6c00ff".repeat(3);
        assert_eq!(login_code(&id[..64]), "8a88 e3dd 7409 f195");
    }

    /// The chain `records` fold to, each written by one member at its HLC
    /// (`t` seconds), signed by `admin` when given: what each did.
    pub(super) fn fold(
        records: &[(u32, Value, Option<&[u8; 32]>)],
    ) -> (Chain, Vec<std::result::Result<(), String>>) {
        let mut chain = Chain::default();
        let done = records
            .iter()
            .enumerate()
            .map(|(seq, (t, r, admin))| {
                let mut r = r.clone();
                if let Some(secret) = admin {
                    r["sig"] = sign_ed25519(&r, secret).into();
                }
                let op = json!({
                    "endpoint": "ab".repeat(32), "seq": seq + 1, "hlc": format!("2026-09-29T00:00:{t:02}.000Z/0000"),
                    "hid": CHAIN_HID, "slug": CHAIN_HID, "kind": "chain", "effect": r, "sig": "",
                });
                chain.step(&Op::parse(&op.to_string()).unwrap())
            })
            .collect();
        (chain, done)
    }

    /// An unset label is the least that tells the chain's members apart
    /// (da-xijlw): one user's laptop and phone are `laptop` and `phone`; a
    /// second database on the laptop names both laptop's; a second user puts
    /// `user@` on every one, until it is out; two still alike take short
    /// ids; and a label given always wins. Read from the records alone, so
    /// any copy holding them shows the same.
    /// HKDF as RFC 5869 says (its cases 1 and 3, the first 32 bytes), and
    /// the account a known PRF output signs in to: the key datum.day shows
    /// for it too (`web/tests/account.test.mjs`), da-nf1p4.
    #[test]
    fn an_account_is_derived_from_its_prf_output_alone() {
        let ikm = [0x0b; 22];
        let salt: Vec<u8> = (0..=0x0c).collect();
        let info: Vec<u8> = (0xf0..=0xf9).collect();
        let rfc1 = "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf";
        let rfc3 = "8da4e775a563c18f715f802a063c5a31b8a11f5c5ee1879ec3454e5f3c738d2d";
        assert_eq!(
            hex(&super::super::account::hkdf32(&salt, &ikm, &info)),
            rfc1
        );
        assert_eq!(hex(&super::super::account::hkdf32(&[], &ikm, &[])), rfc3);
        let account = account_keys(&[7; 32]);
        assert_eq!(
            ed25519_admin_key(&account.sign),
            "ed25519:f71518e0672bdcd79e5cb2e5a1143eaaa5699998a08f28b2fa10716998e761ef"
        );
        assert_eq!(
            hex(&account.seal),
            "5b712a5a6862933fbe6a684d54349dd26b9871bebe9d10000e3060235bb8fb81"
        );
        assert_ne!(account.sign, account_keys(&[8; 32]).sign);
    }

    #[test]
    fn a_label_is_the_least_that_tells_the_chains_members_apart() {
        fn add(ops: &mut Vec<Op>, by: &str, mut rec: Value) -> Vec<String> {
            let t = ops.len() + 1;
            rec["chain"] = "c1".into();
            let op = json!({
                "endpoint": by, "seq": t, "hlc": format!("2026-09-29T00:{:02}:{:02}.000Z/0000", t / 60, t % 60),
                "hid": CHAIN_HID, "slug": CHAIN_HID, "kind": "chain", "effect": rec, "sig": "",
            });
            ops.push(Op::parse(&op.to_string()).unwrap());
            let chain = Chain::fold(ops.clone());
            assert!(chain.rejected.is_empty(), "{:?}", chain.rejected);
            chain.members.iter().map(|m| m.label.clone()).collect()
        }
        fn describe(who: &str, user: &str, host: &str, db: &str) -> Value {
            json!({"type": "describe", "endpoint": who, "label": "old", "auto": true,
                "user": user, "host": host, "db": db})
        }
        fn join(ops: &mut Vec<Op>, who: &str, user: &str, host: &str, db: &str) -> Vec<String> {
            let first = ops[0].endpoint.clone();
            let invite = json!({"type": "invite", "invite_id": who, "secret_hash": sha256_hex(who),
                "expires": "2099-01-01T00:00:00Z", "caps": {}});
            add(ops, &first, invite);
            let admit = json!({"type": "admit", "endpoint": who, "label": "new", "via": who, "secret": who});
            add(ops, &first, admit);
            add(ops, who, describe(who, user, host, db))
        }
        let [a, b, c, d, e] = ["a1", "b2", "c3", "d4", "e5"].map(|h| h.repeat(32));
        let ops = &mut Vec::new();
        add(
            ops,
            &a,
            json!({"type": "genesis", "admins": [], "label": "a"}),
        );
        assert_eq!(
            add(ops, &a, describe(&a, "ann", "laptop", "data")),
            ["laptop"]
        );
        assert_eq!(join(ops, &b, "ann", "phone", "data"), ["laptop", "phone"]);
        assert_eq!(
            join(ops, &c, "ann", "laptop", "work"),
            ["laptop (data)", "phone", "laptop (work)"]
        );
        assert_eq!(
            join(ops, &d, "bob", "desk", "data"),
            [
                "ann@laptop (data)",
                "ann@phone",
                "ann@laptop (work)",
                "bob@desk"
            ]
        );
        let given = json!({"type": "describe", "endpoint": d, "label": "kitchen", "user": "bob", "host": "desk"});
        assert_eq!(
            add(ops, &d, given),
            [
                "ann@laptop (data)",
                "ann@phone",
                "ann@laptop (work)",
                "kitchen"
            ]
        );
        // Bob's desk out, one user is left: no `user@`.
        assert_eq!(
            add(ops, &a, json!({"type": "revoke", "endpoint": d})),
            ["laptop (data)", "phone", "laptop (work)", "kitchen"]
        );
        let shown = join(ops, &e, "ann", "phone", "data");
        let alike = |id: &str| format!("phone (data) {}", &id[..10]);
        assert_eq!((&shown[1], &shown[4]), (&alike(&b), &alike(&e)));
        // e gone, b is the phone again; e, listed beside the chain, is told
        // apart from it, and b does not grow for it.
        let shown = add(ops, &a, json!({"type": "revoke", "endpoint": e}));
        assert_eq!(
            (&shown[1], &shown[4]),
            (&"phone".into(), &"phone (data)".into())
        );
    }

    /// A member's own describe binds its endpoint to the device key that
    /// signed it (da-n0uj1.2); a signature over another endpoint or chain,
    /// or by another key than the one named, binds nothing, and the record
    /// still folds. A describe of it by another member leaves the binding.
    #[test]
    fn a_describe_binds_its_endpoint_to_the_device_that_signed_it() {
        let [a, b] = ["a1", "b2"].map(|h| h.repeat(32));
        let (device, other) = ([7u8; 32], [8u8; 32]);
        let mut ops = Vec::new();
        let mut add = |by: &str, mut rec: Value| {
            let t = ops.len() + 1;
            rec["chain"] = "c1".into();
            let op = json!({
                "endpoint": by, "seq": t, "hlc": format!("2026-09-29T00:00:{t:02}.000Z/0000"),
                "hid": CHAIN_HID, "slug": CHAIN_HID, "kind": "chain", "effect": rec, "sig": "",
            });
            ops.push(Op::parse(&op.to_string()).unwrap());
            let chain = Chain::fold(ops.clone());
            assert!(chain.rejected.is_empty(), "{:?}", chain.rejected);
            chain.member(&a).unwrap().device.clone()
        };
        let describe = |label: &str, (key, sig): (String, String)| {
            json!({"type": "describe", "endpoint": a, "label": label,
                "device_key": key, "device_sig": sig})
        };
        add(&a, json!({"type": "genesis", "admins": [], "label": "a"}));
        let (key, sig) = bind_device(&device, "c1", &a);
        assert_eq!(
            add(&a, describe("laptop", (key.clone(), sig))),
            Some(key.clone())
        );
        // Signed over b, over another chain, by another key: bound to nothing.
        let forged = [
            bind_device(&device, "c1", &b),
            bind_device(&device, "c2", &a),
            (key.clone(), bind_device(&other, "c1", &a).1),
        ];
        for (n, forged) in forged.into_iter().enumerate() {
            assert_eq!(add(&a, describe(&format!("forged {n}"), forged)), None);
        }
        assert_eq!(
            add(&a, describe("again", bind_device(&device, "c1", &a))),
            Some(key.clone())
        );
        let invite = json!({"type": "invite", "invite_id": "i", "secret_hash": sha256_hex("s"),
            "expires": "2099-01-01T00:00:00Z", "caps": {}});
        add(&a, invite);
        add(
            &a,
            json!({"type": "admit", "endpoint": b, "label": "b", "via": "i", "secret": "s"}),
        );
        // b renames a in the open chain, carrying no binding: a keeps it.
        let rename = json!({"type": "describe", "endpoint": a, "label": "desk"});
        assert_eq!(add(&b, rename), Some(key.clone()));
        // a's own describe without one (an older build) binds nothing.
        assert_eq!(
            add(&a, json!({"type": "describe", "endpoint": a, "label": "x"})),
            None
        );
    }

    /// A where is a grant record to no device (da-kvp9q): read with its
    /// chain's id alone, by no other chain's and by no device's key, so a
    /// build before it passes it on and opens nothing.
    #[test]
    fn a_where_opens_with_its_chain_alone() {
        let addr = json!({"id": "x", "addrs": []});
        let [to, eph, sealed] = seal_where("c2", &addr).unwrap();
        let g = Grant {
            to,
            eph,
            sealed,
            hlc: String::new(),
            by: String::new(),
            expires: None,
            own: None,
        };
        assert!(unhex::<32>(&g.to).is_some() && unhex::<32>(&g.eph).is_some());
        assert_eq!(open_where(&g, "c2"), Some(addr));
        assert!(!says_where(&g, "c3"));
        assert_eq!(open_where(&g, "c3"), None);
        assert_eq!(open_grant(&g), None);
        let torn = Grant {
            sealed: "AAAA".into(),
            ..g
        };
        assert_eq!(open_where(&torn, "c2"), None);
    }

    /// A login (da-mzqs4) opens for the device it is sealed to and the nonce
    /// it names alone: another device's key, or another login's, is refused.
    #[test]
    fn a_login_opens_for_its_device_and_nonce_alone() {
        fn seven() -> Option<String> {
            Some("07".repeat(32))
        }
        fn eight() -> Option<String> {
            Some("08".repeat(32))
        }
        let to = hex(SigningKey::from_bytes(&[7u8; 32])
            .verifying_key()
            .as_bytes());
        let m = seal_login(&to, "n1", &[9u8; 32]).unwrap();
        super::super::set_device_source(seven);
        assert_eq!(open_login(m.as_bytes(), "n1"), Ok([9u8; 32]));
        let other = open_login(m.as_bytes(), "n2").unwrap_err();
        assert!(other.starts_with("for another login"), "{other}");
        super::super::set_device_source(eight);
        assert_eq!(
            open_login(m.as_bytes(), "n1"),
            Err("sealed to another device's key".into())
        );
        assert_eq!(open_login(b"junk", "n1"), Err("not a sign-in".into()));
    }

    /// A grant (da-n0uj1.4) is a member's message to a device, sealed to its
    /// key: unsigned by an admin even in a locked chain, refused of a
    /// reader, and opened by that device's key alone, the payload whole.
    #[test]
    fn a_grant_opens_for_its_device_alone() {
        let admin = [3u8; 32];
        let [a, b, c] = ["a1", "b2", "c3"].map(|h| h.repeat(32));
        let mut ops = Vec::new();
        let mut add = |by: &str, mut rec: Value| {
            let t = ops.len() + 1;
            rec["chain"] = "c1".into();
            if by == a && rec["type"] != "admit" {
                rec["sig"] = sign_ed25519(&rec, &admin).into();
            }
            let op = json!({
                "endpoint": by, "seq": t, "hlc": format!("2026-10-28T00:00:{t:02}.000Z/0000"),
                "hid": CHAIN_HID, "slug": CHAIN_HID, "kind": "chain", "effect": rec, "sig": "",
            });
            ops.push(Op::parse(&op.to_string()).unwrap());
            Chain::fold(ops.clone())
        };
        let admins = json!([{"key": ed25519_admin_key(&admin), "label": "k"}]);
        add(
            &a,
            json!({"type": "genesis", "admins": admins, "label": "a"}),
        );
        for (who, id, caps) in [(&b, "i1", json!({"role": "reader"})), (&c, "i2", json!({}))] {
            let invite = json!({"type": "invite", "invite_id": id, "secret_hash": sha256_hex(id),
                "expires": "2099-01-01T00:00:00Z", "caps": caps});
            add(&a, invite);
            add(
                &a,
                json!({"type": "admit", "endpoint": who, "label": id, "via": id, "secret": id}),
            );
        }
        fn seven() -> Option<String> {
            Some("07".repeat(32))
        }
        fn eight() -> Option<String> {
            Some("08".repeat(32))
        }
        let to = hex(SigningKey::from_bytes(&[7u8; 32])
            .verifying_key()
            .as_bytes());
        let payload = json!({"ticket": "t", "chain": "c2"});
        let (eph, sealed) = seal_grant(&to, &payload).unwrap();
        let (own_eph, own_sealed) = seal_grant(&to, &json!({"chain": "c2"})).unwrap();
        let grant = json!({
            "type": "grant", "to": to, "eph": eph, "sealed": sealed,
            "expires": "2030-01-01T00:00:00Z", "own_eph": own_eph, "own_sealed": own_sealed,
        });
        let chain = add(&c, grant.clone());
        assert!(chain.rejected.is_empty(), "{:?}", chain.rejected);
        let g = &chain.grants[0];
        assert_eq!((g.to.as_str(), g.by.as_str()), (to.as_str(), c.as_str()));
        let mut again = grant.clone();
        again["created"] = "later".into();
        let chain = add(&b, again);
        assert_eq!(chain.grants.len(), 1, "a reader's grant is refused");
        super::super::set_device_source(seven);
        assert_eq!(open_grant(g), Some(payload.clone()));
        assert_eq!(g.expires.as_deref(), Some("2030-01-01T00:00:00Z"));
        assert_eq!(open_own_grant(g), Some(json!({"chain": "c2"})));
        let mut torn = g.clone();
        torn.sealed.replace_range(
            ..2,
            if torn.sealed.starts_with("AA") {
                "BB"
            } else {
                "AA"
            },
        );
        assert_eq!(open_grant(&torn), None, "a sealed grant is tamper-evident");
        // Sealed under a small-order `eph`, whose shared secret is all
        // zeros: anyone could make it, and it opens nothing.
        let mut weak = g.clone();
        let identity = {
            let mut p = [0u8; 32];
            p[0] = 1;
            p
        };
        let key = seal::sealing_key(GRANT, [0u8; 32], &identity, &unhex::<32>(&to).unwrap());
        let forged = {
            use aes_gcm::aead::{Aead, KeyInit};
            let c = aes_gcm::Aes256Gcm::new(&key);
            c.encrypt(&Default::default(), payload.to_string().as_bytes())
                .unwrap()
        };
        (weak.eph, weak.sealed) = (hex(&identity), BASE64URL_NOPAD.encode(&forged));
        assert_eq!(
            open_grant(&weak),
            None,
            "a small-order ephemeral key opens nothing"
        );
        super::super::set_device_source(eight);
        assert_eq!(open_grant(g), None, "another device's key opens nothing");
    }

    /// The last admin goes only with `unlock` (da-aam46), and the chain is
    /// open from then on — not before: a member's act made while it was
    /// locked stays refused.
    #[test]
    fn the_last_admin_is_removed_only_by_an_unlock() {
        let secret = [3u8; 32];
        let key = ed25519_admin_key(&secret);
        let c = |r: Value| {
            let mut r = r;
            r["chain"] = "c1".into();
            r
        };
        let genesis =
            c(json!({"type": "genesis", "admins": [{"key": key, "label": "k"}], "label": "a"}));
        let remove = c(json!({"type": "remove_admin", "key": key}));
        let mut unlock = remove.clone();
        unlock["unlock"] = true.into();
        let invite = |id: &str| {
            c(
                json!({"type": "invite", "invite_id": id, "secret_hash": "h", "expires": "2099-01-01T00:00:00Z", "caps": {}}),
            )
        };
        let (chain, done) = fold(&[
            (1, genesis, Some(&secret)),
            (2, invite("locked"), None),
            (3, remove, Some(&secret)),
            (4, unlock, Some(&secret)),
            (5, invite("open"), None),
        ]);
        assert!(done[1]
            .as_ref()
            .unwrap_err()
            .contains("not signed by an admin"));
        assert_eq!(
            done[2],
            Err("the last admin is removed only by an unlock".into())
        );
        assert_eq!(done[3], Ok(()));
        assert_eq!(done[4], Ok(()));
        assert!(chain.is_open());
        assert_eq!(chain.unlocks.len(), 1);
        assert_eq!(chain.unlocks[0].0, "k");
    }

    /// One approval for a batch (da-7bjai): each record carrying the batch
    /// and the admin's signature over it is taken, the genesis too; a record
    /// altered after, or one the batch does not name, is refused, as is a
    /// batch the admin did not sign.
    #[test]
    fn a_batchs_approval_takes_each_record_it_names_and_no_other() {
        let secret = [3u8; 32];
        let key = ed25519_admin_key(&secret);
        let invite = |id: &str| {
            json!({"type": "invite", "chain": "c1", "invite_id": id, "secret_hash": "h",
                   "expires": "2099-01-01T00:00:00Z", "caps": {}})
        };
        let approved = vec![
            json!({"type": "genesis", "chain": "c1", "admins": [{"key": key, "label": "k"}], "label": "a"}),
            invite("one"),
            invite("two"),
        ];
        let b = batch(&approved);
        let sig = hex(&SigningKey::from_bytes(&secret).sign(&digest(&b)).to_bytes());
        let signed = |r: &Value, b: &Value, sig: &str| {
            let mut r = r.clone();
            (r["batch"], r["sig"]) = (b.clone(), sig.into());
            r
        };
        let mut altered = signed(&approved[2], &b, &sig);
        altered["caps"] = json!({"role": "reader"});
        let unnamed = signed(&invite("three"), &b, &sig);
        let mut padded = b.clone();
        padded
            .as_array_mut()
            .unwrap()
            .push(hex(&record_digest(&invite("four"))).into());
        let forged = signed(&invite("four"), &padded, &sig);
        let (chain, done) = fold(&[
            (1, signed(&approved[0], &b, &sig), None),
            (2, signed(&approved[1], &b, &sig), None),
            (3, altered, None),
            (4, unnamed, None),
            (5, forged, None),
            (6, signed(&approved[2], &b, &sig), None),
        ]);
        assert_eq!(done[0], Ok(()));
        assert_eq!(done[1], Ok(()));
        let names = "a batch's approval that does not name this record";
        assert_eq!(done[2], Err(names.into()));
        assert_eq!(done[3], Err(names.into()));
        assert!(done[4]
            .as_ref()
            .unwrap_err()
            .contains("not signed by an admin"));
        assert_eq!(done[5], Ok(()));
        assert!(chain.holds(&invite("two")) && !chain.holds(&invite("three")));
    }

    /// A purge (da-ry11c) refuses every op of its endpoint, whenever made,
    /// and revokes it; no copy purges itself; an old chain's unpurge still
    /// stands only while the purge is the newest act about the endpoint,
    /// and leaves the revoke.
    #[test]
    fn a_purge_refuses_every_op_and_an_unpurge_needs_it_to_be_the_newest_act() {
        let (a, b) = ("ab".repeat(32), "cd".repeat(32));
        let at = |t: u32| format!("2026-09-29T00:00:{t:02}.000Z/0000");
        let mut chain = Chain::default();
        let mut step = |t: u32, rec: Value| {
            let mut rec = rec;
            rec["chain"] = "c1".into();
            rec["created"] = at(t).into();
            let op = json!({
                "endpoint": a, "seq": t, "hlc": at(t), "hid": CHAIN_HID,
                "slug": CHAIN_HID, "kind": "chain", "effect": rec, "sig": "",
            });
            let done = chain.step(&Op::parse(&op.to_string()).unwrap());
            let m = chain
                .member(&b)
                .map(|m| (m.purged.is_some(), m.revoked.is_some()));
            (done, m, chain.allows(&b, &at(1), 1).is_ok())
        };
        let it = |kind: &str, who: &str| json!({"type": kind, "endpoint": who});
        assert_eq!(
            step(1, json!({"type": "genesis", "admins": [], "label": "a"})).0,
            Ok(())
        );
        let invite = json!({"type": "invite", "invite_id": "i", "secret_hash": sha256_hex("s"),
            "expires": "2099-01-01T00:00:00Z", "caps": {}});
        assert_eq!(step(2, invite).0, Ok(()));
        let admit =
            json!({"type": "admit", "endpoint": b, "label": "b", "via": "i", "secret": "s"});
        assert_eq!(step(3, admit).0, Ok(()));
        assert_eq!(step(4, it("unpurge", &b)).0, Err("not purged".into()));
        assert_eq!(
            step(5, it("purge", &a)).0,
            Err("a copy does not unjoin itself".into())
        );
        // An op from before the purge — and before the admit — is refused.
        assert_eq!(
            step(6, it("purge", &b)),
            (Ok(()), Some((true, true)), false)
        );
        assert_eq!(chain_err(&step(7, it("purge", &b))), "already unjoined");
        assert_eq!(
            step(8, it("unpurge", &b)),
            (Ok(()), Some((false, true)), true)
        );
        assert_eq!(step(9, it("purge", &b)).0, Ok(()));
        assert_eq!(step(10, it("revoke", &b)).0, Ok(()));
        assert_eq!(
            chain_err(&step(11, it("unpurge", &b))),
            "an act about it came after its purge"
        );
        // A fresh invite re-admits it as at a first connection (da-q4rau):
        // the purge goes with the revoke, and its old op is allowed again.
        let invite = json!({"type": "invite", "invite_id": "j", "secret_hash": sha256_hex("t"),
            "expires": "2099-01-01T00:00:00Z", "caps": {}});
        assert_eq!(step(12, invite).0, Ok(()));
        let admit =
            json!({"type": "admit", "endpoint": b, "label": "b", "via": "j", "secret": "t"});
        assert_eq!(step(13, admit), (Ok(()), Some((false, false)), true));
        assert_eq!(chain_err(&step(14, it("unpurge", &b))), "not purged");
    }

    /// A pin is an admin act in a locked chain, the latest standing and an
    /// empty one unpinning; an ask to upgrade is a member's message,
    /// unsigned, which a reader cannot write (da-w8zp5).
    #[test]
    fn a_pin_takes_an_admin_and_an_ask_to_upgrade_a_member() {
        let [a, b, r] = ["ab", "cd", "01"].map(|h| h.repeat(32));
        let at = |t: u32| format!("2026-11-05T00:00:{t:02}.000Z/0000");
        let secret = [5u8; 32];
        let mut chain = Chain::default();
        let mut step = |t: u32, by: &str, signed: bool, mut rec: Value| {
            rec["chain"] = "c1".into();
            rec["created"] = at(t).into();
            if signed {
                rec["sig"] = sign_ed25519(&rec, &secret).into();
            }
            let op = json!({
                "endpoint": by, "seq": t, "hlc": at(t), "hid": CHAIN_HID,
                "slug": CHAIN_HID, "kind": "chain", "effect": rec, "sig": "",
            });
            let done = chain.step(&Op::parse(&op.to_string()).unwrap());
            let shown = |a: &Option<Asked>| a.as_ref().map(|a| (a.version.clone(), a.by.clone()));
            (done, shown(&chain.pin), shown(&chain.upgrade))
        };
        let admins = json!([{"key": ed25519_admin_key(&secret), "label": "k"}]);
        let genesis = json!({"type": "genesis", "admins": admins, "label": "a"});
        assert_eq!(step(1, &a, true, genesis).0, Ok(()));
        for (t, who, role) in [(2, &b, "member"), (4, &r, "reader")] {
            let invite = json!({"type": "invite", "invite_id": who, "secret_hash": sha256_hex(who),
                "expires": "2099-01-01T00:00:00Z", "caps": {"role": role}});
            assert_eq!(step(t, &a, true, invite).0, Ok(()));
            let admit =
                json!({"type": "admit", "endpoint": who, "label": role, "via": who, "secret": who});
            assert_eq!(step(t + 1, &a, false, admit).0, Ok(()));
        }
        let pin = |v: &str| json!({"type": "pin", "version": v});
        assert!(step(6, &b, false, pin("3.2"))
            .0
            .unwrap_err()
            .contains("not signed by an admin"));
        assert!(step(7, &b, true, pin("three"))
            .0
            .unwrap_err()
            .contains("a pin is a version"));
        let pinned = Some((Some("3.2".to_string()), b.clone()));
        assert_eq!(
            step(8, &b, true, pin("3.2")),
            (Ok(()), pinned.clone(), None)
        );
        let ask = json!({"type": "upgrade", "datum": "3.2.9-beta (abc1234)"});
        assert!(step(9, &r, false, ask.clone())
            .0
            .unwrap_err()
            .contains("reader"));
        let asked = Some((Some("3.2.9-beta (abc1234)".to_string()), b.clone()));
        assert_eq!(step(10, &b, false, ask), (Ok(()), pinned, asked.clone()));
        assert_eq!(step(11, &a, true, pin("")), (Ok(()), None, asked));
    }

    /// A `3.<minor>` pin takes every build of its minor; a full one only the
    /// builds up to it.
    #[test]
    fn a_build_past_a_pin() {
        for (build, pin, past) in [
            ("3.2.2503-beta (abc1234)", "3.2", false),
            ("datum 3.3.0-beta (abc1234)", "3.2", true),
            ("3.1.9", "3.2", false),
            ("3.2.2503-beta", "3.2.2503", false),
            ("3.2.2504-beta", "3.2.2503", true),
            ("4.0.1", "3.9.9", true),
            ("nonsense", "3.2", true),
        ] {
            assert_eq!(past_pin(build, pin), past, "{build} past {pin}");
        }
        // `--to 3.2` is the minor's newest, which may be past a full pin.
        assert!(past_pin("3.2", "3.2.2503"));
        assert!(at_least("3.2.9-beta", "3.2.9") && !at_least("3.2.8", "3.2.9"));
        assert!(held_at("3.2.9", "3.2.9") && !held_at("3.2.9", "3.2"));
        assert!(held_at("3.3.1", "3.2") && !held_at("3.2.8", "3.2.9"));
        assert_eq!(version_parts("v3.2"), Some((3, 2, None)));
        assert_eq!(version_parts("3.2.x"), None);
        assert_eq!(version_parts("3.2.5x"), None);
    }

    /// In a locked chain an order that a member delete its copy takes an
    /// admin and expels it at once (da-n0uj1.6); no copy orders itself, nor
    /// is one ordered twice. Its answer, `erased`, is a member's message,
    /// unsigned, which a reader cannot write and which needs the order. An
    /// unjoined member may be ordered too. A fresh invite takes both away.
    #[test]
    fn an_order_to_wipe_takes_an_admin_and_its_answer_a_member() {
        let [a, b, c, r] = ["ab", "cd", "ef", "01"].map(|h| h.repeat(32));
        let at = |t: u32| format!("2026-09-29T00:00:{t:02}.000Z/0000");
        let secret = [5u8; 32];
        let mut chain = Chain::default();
        let mut step = |t: u32, by: &str, signed: bool, mut rec: Value| {
            rec["chain"] = "c1".into();
            rec["created"] = at(t).into();
            if signed {
                rec["sig"] = sign_ed25519(&rec, &secret).into();
            }
            let op = json!({
                "endpoint": by, "seq": t, "hlc": at(t), "hid": CHAIN_HID,
                "slug": CHAIN_HID, "kind": "chain", "effect": rec, "sig": "",
            });
            let done = chain.step(&Op::parse(&op.to_string()).unwrap());
            let m = chain
                .member(&b)
                .map(|m| (m.erase.is_some(), m.erased.is_some()));
            (done, m, chain.allows(&b, &at(t), 1).is_ok())
        };
        let admins = json!([{"key": ed25519_admin_key(&secret), "label": "k"}]);
        let genesis = json!({"type": "genesis", "admins": admins, "label": "a"});
        assert_eq!(step(1, &a, true, genesis).0, Ok(()));
        for (t, who, role) in [(2, &b, "member"), (4, &c, "member"), (6, &r, "reader")] {
            let invite = json!({"type": "invite", "invite_id": who, "secret_hash": sha256_hex(who),
                "expires": "2099-01-01T00:00:00Z", "caps": {"role": role}});
            assert_eq!(step(t, &a, true, invite).0, Ok(()));
            let admit =
                json!({"type": "admit", "endpoint": who, "label": role, "via": who, "secret": who});
            assert_eq!(step(t + 1, &a, false, admit).0, Ok(()));
        }
        let it = |kind: &str, who: &str| json!({"type": kind, "endpoint": who});
        assert_eq!(
            step(8, &a, true, it("erase", &a)).0,
            Err("a copy does not wipe itself: it leaves".into())
        );
        assert!(chain_err(&step(9, &a, false, it("erase", &b))).contains("not signed by an admin"));
        assert_eq!(
            chain_err(&step(10, &a, true, it("erased", &b))),
            "not ordered to delete its copy"
        );
        assert_eq!(
            step(11, &a, true, it("erase", &b)),
            (Ok(()), Some((true, false)), false)
        );
        assert_eq!(
            chain_err(&step(12, &c, true, it("erase", &b))),
            "ordered to delete its copy already"
        );
        assert!(chain_err(&step(13, &r, false, it("erased", &b))).contains("reader"));
        assert_eq!(
            step(14, &c, false, it("erased", &b)),
            (Ok(()), Some((true, true)), false)
        );
        assert_eq!(
            chain_err(&step(15, &a, false, it("erased", &b))),
            "its copy is deleted already"
        );
        // An unjoined device's copy is its own still: it may be wiped too.
        assert_eq!(step(16, &a, true, it("purge", &c)).0, Ok(()));
        assert_eq!(step(17, &a, true, it("erase", &c)).0, Ok(()));
        let invite = json!({"type": "invite", "invite_id": "j", "secret_hash": sha256_hex("j"),
            "expires": "2099-01-01T00:00:00Z", "caps": {}});
        assert_eq!(step(18, &a, true, invite).0, Ok(()));
        let admit =
            json!({"type": "admit", "endpoint": b, "label": "b", "via": "j", "secret": "j"});
        assert_eq!(
            step(19, &a, false, admit),
            (Ok(()), Some((false, false)), true)
        );
    }

    fn chain_err<T>(r: &(std::result::Result<(), String>, T, bool)) -> String {
        r.0.clone().unwrap_err()
    }

    /// `holds` (da-bjxts) knows a record the fold took by its unsigned
    /// form, which is what a CLI waiting at the passkey prompt holds, and
    /// not one it refused.
    #[test]
    fn holds_is_the_taken_record_signed_or_not() {
        let secret = [4u8; 32];
        let key = ed25519_admin_key(&secret);
        let genesis = json!({"type": "genesis", "chain": "c1", "admins": [{"key": key, "label": "k"}], "label": "a"});
        let revoke = json!({"type": "revoke", "chain": "c1", "endpoint": "ab".repeat(32)});
        let refused = json!({"type": "revoke", "chain": "c1", "endpoint": "cd".repeat(32)});
        let (chain, done) = fold(&[
            (1, genesis, Some(&secret)),
            (2, revoke.clone(), Some(&secret)),
            (3, refused.clone(), None),
        ]);
        assert_eq!(done[1], Ok(()));
        assert!(done[2].is_err());
        let mut signed = revoke.clone();
        signed["sig"] = sign_ed25519(&revoke, &secret).into();
        assert!(chain.holds(&revoke) && chain.holds(&signed));
        assert!(!chain.holds(&refused));
    }

    /// A reader (da-9yvb6): admitted by a reader invite, it describes
    /// itself and writes nothing else — no invite, revoke, role or describe
    /// of another, and no entry op — in an open chain as in a locked one,
    /// even signed by an admin key. Its role changes at a `role` record's
    /// HLC, either way.
    #[test]
    fn a_readers_acts_are_refused_and_its_role_changes_at_a_records_hlc() {
        let (a, r) = ("ab".repeat(32), "cd".repeat(32));
        let at = |t: u32| format!("2026-09-29T00:00:{t:02}.000Z/0000");
        for locked in [false, true] {
            let secret = [5u8; 32];
            let admins = match locked {
                true => json!([{"key": ed25519_admin_key(&secret), "label": "k"}]),
                false => json!([]),
            };
            let mut chain = Chain::default();
            let step = |chain: &mut Chain, t: u32, by: &str, mut rec: Value| {
                rec["chain"] = "c1".into();
                rec["created"] = at(t).into();
                if locked && rec["type"] != "admit" {
                    rec["sig"] = sign_ed25519(&rec, &secret).into();
                }
                let op = json!({
                    "endpoint": by, "seq": t, "hlc": at(t), "hid": CHAIN_HID,
                    "slug": CHAIN_HID, "kind": "chain", "effect": rec, "sig": "",
                });
                let done = chain.step(&Op::parse(&op.to_string()).unwrap());
                (done, chain.allows(&r, &at(t), 1).is_ok())
            };
            let describe = |who: &str| json!({"type": "describe", "endpoint": who, "label": "x"});
            let role =
                |who: &str, role: &str| json!({"type": "role", "endpoint": who, "role": role});
            let invite = json!({"type": "invite", "invite_id": "i1", "secret_hash": sha256_hex("s"),
                "expires": "2099-01-01T00:00:00Z", "caps": {"role": "reader"}});
            assert_eq!(
                step(
                    &mut chain,
                    1,
                    &a,
                    json!({"type": "genesis", "admins": admins, "label": "a"})
                )
                .0,
                Ok(())
            );
            assert_eq!(step(&mut chain, 2, &a, invite).0, Ok(()));
            let admit =
                json!({"type": "admit", "endpoint": r, "label": "r", "via": "i1", "secret": "s"});
            assert_eq!(step(&mut chain, 3, &a, admit), (Ok(()), false));
            assert_eq!(chain.member(&r).unwrap().role(), Role::Reader);
            assert_eq!(step(&mut chain, 4, &r, describe(&r)), (Ok(()), false));
            let invite = json!({"type": "invite", "invite_id": "i2", "secret_hash": "h",
                "expires": "2099-01-01T00:00:00Z", "caps": {}});
            for (t, rec) in [
                (5, invite),
                (6, json!({"type": "revoke", "endpoint": a})),
                (7, role(&r, "member")),
                (8, describe(&a)),
            ] {
                let (done, allowed) = step(&mut chain, t, &r, rec);
                assert_eq!(done, Err(format!("its writer is {READER}")), "{t}");
                assert!(!allowed);
            }
            // Promoted at 10: allowed from then on, and not before.
            assert_eq!(step(&mut chain, 10, &a, role(&r, "member")), (Ok(()), true));
            assert!(chain.allows(&r, &at(9), 1).is_err());
            // A member demoted at 12: allowed before it, refused after.
            assert_eq!(step(&mut chain, 12, &a, role(&a, "reader")).0, Ok(()));
            assert!(chain.allows(&a, &at(11), 1).is_ok());
            assert_eq!(chain.allows(&a, &at(13), 1), Err(READER.into()));
            assert_eq!(
                step(&mut chain, 14, &a, role(&r, "admin")).0.unwrap_err(),
                format!("its writer is {READER}")
            );
            assert_eq!(
                step(&mut chain, 15, &r, role(&r, "admin")).0.unwrap_err(),
                "a role is member, reader or writer, not \"admin\""
            );
        }
    }

    /// A departure (da-dsob1) is its own writer's, unsigned in a locked
    /// chain and a reader's too: past its own seq the member is out, its ops
    /// up to it stand, and no copy leaves for another or leaves twice. An op
    /// signed past it and dated before it is refused (da-3eomk).
    #[test]
    fn a_member_or_reader_leaves_only_itself_and_is_out_from_then_on() {
        let (a, r) = ("ab".repeat(32), "cd".repeat(32));
        let at = |t: u32| format!("2026-09-29T00:00:{t:02}.000Z/0000");
        let secret = [6u8; 32];
        let mut chain = Chain::default();
        let step = |chain: &mut Chain, t: u32, by: &str, mut rec: Value| {
            rec["chain"] = "c1".into();
            rec["created"] = at(t).into();
            if !matches!(rec["type"].as_str(), Some("admit" | "leave")) {
                rec["sig"] = sign_ed25519(&rec, &secret).into();
            }
            let op = json!({
                "endpoint": by, "seq": t, "hlc": at(t), "hid": CHAIN_HID,
                "slug": CHAIN_HID, "kind": "chain", "effect": rec, "sig": "",
            });
            chain.step(&Op::parse(&op.to_string()).unwrap())
        };
        let admins = json!([{"key": ed25519_admin_key(&secret), "label": "k"}]);
        let leave = |who: &str| json!({"type": "leave", "endpoint": who});
        assert_eq!(
            step(
                &mut chain,
                1,
                &a,
                json!({"type": "genesis", "admins": admins, "label": "a"})
            ),
            Ok(())
        );
        let invite = json!({"type": "invite", "invite_id": "i", "secret_hash": sha256_hex("s"),
            "expires": "2099-01-01T00:00:00Z", "caps": {"role": "reader"}});
        assert_eq!(step(&mut chain, 2, &a, invite), Ok(()));
        let admit =
            json!({"type": "admit", "endpoint": r, "label": "r", "via": "i", "secret": "s"});
        assert_eq!(step(&mut chain, 3, &a, admit), Ok(()));
        assert_eq!(
            step(&mut chain, 4, &a, leave(&r)),
            Err("a copy leaves the chain only itself".into())
        );
        assert_eq!(step(&mut chain, 5, &r, leave(&r)), Ok(()));
        assert_eq!(step(&mut chain, 6, &a, leave(&a)), Ok(()));
        let m = chain.member(&a).unwrap();
        assert_eq!(
            (m.left.as_deref(), m.revoked.as_deref()),
            (Some(at(6).as_str()), Some(at(6).as_str()))
        );
        assert!(chain.member(&r).unwrap().left.is_some());
        assert!(chain.allows(&a, &at(5), 1).is_ok());
        assert!(chain.allows(&a, &at(5), 5).is_ok());
        assert!(chain.allows(&a, &at(7), 7).is_err());
        let backdated = chain.allows(&a, &at(5), 7).unwrap_err();
        assert!(
            backdated.contains("made after its endpoint left"),
            "{backdated}"
        );
        let again = step(&mut chain, 7, &a, leave(&a)).unwrap_err();
        assert!(again.contains("made after its endpoint left"), "{again}");
    }

    /// A filter (da-u81u1) is a reader's, names its fields, and its `of`
    /// counts them among the database's: a record saying less is refused.
    #[test]
    fn a_filter_is_a_readers_and_its_of_counts_its_own_fields() {
        let f = |v: Value, role| Filter::parse(&v, role);
        let ok = f(json!({"fields": ["a"], "of": 3}), Role::Reader);
        assert_eq!(ok.unwrap().unwrap().of, 3);
        assert_eq!(f(json!({}), Role::Reader), Ok(None));
        for bad in [
            json!({"fields": ["a", "b"], "of": 1}),
            json!({"fields": ["a"]}),
            json!({"fields": [], "of": 1}),
            json!({"fields": ["a", 2], "of": 2}),
        ] {
            assert!(f(bad.clone(), Role::Reader).is_err(), "{bad}");
        }
        assert!(f(json!({"fields": ["a"], "of": 3}), Role::Member).is_err());
    }

    /// A software authenticator: a fixed P-256 key signing as a passkey would.
    fn authenticator() -> (p256::ecdsa::SigningKey, String) {
        let sk = p256::ecdsa::SigningKey::from_slice(&[7u8; 32]).unwrap();
        let point = sk.verifying_key().to_sec1_point(false);
        (
            sk,
            format!("es256:{}", BASE64URL_NOPAD.encode(point.as_bytes())),
        )
    }

    struct Assertion {
        rp_id: &'static str,
        flags: u8,
        kind: &'static str,
        origin: &'static str,
        cross_origin: bool,
        high_s: bool,
        challenge: [u8; 32],
    }

    fn good(challenge: [u8; 32]) -> Assertion {
        Assertion {
            rp_id: RP_ID,
            flags: 0x05,
            kind: "webauthn.get",
            origin: ORIGIN,
            cross_origin: false,
            high_s: false,
            challenge,
        }
    }

    fn code(sk: &p256::ecdsa::SigningKey, a: &Assertion, tamper: bool) -> String {
        let mut auth = Sha256::digest(a.rp_id.as_bytes()).to_vec();
        auth.push(a.flags);
        auth.extend([0, 0, 0, 0]); // signCount: synced passkeys report 0
        let client = json!({
            "type": a.kind, "origin": a.origin, "crossOrigin": a.cross_origin,
            "challenge": BASE64URL_NOPAD.encode(&a.challenge),
        })
        .to_string();
        let signed = [auth.as_slice(), &Sha256::digest(client.as_bytes())].concat();
        let mut sig: p256::ecdsa::Signature = p256::ecdsa::signature::Signer::sign(sk, &signed);
        if a.high_s {
            let (r, s) = sig.split_scalars();
            sig = p256::ecdsa::Signature::from_scalars(r.to_bytes(), (-*s).to_bytes()).unwrap();
            assert_ne!(sig.normalize_s(), sig, "the vector is high-S");
        }
        let mut sig = sig.to_der().as_bytes().to_vec();
        if tamper {
            let n = sig.len();
            sig[n - 1] ^= 1;
        }
        let mut out = Vec::new();
        for part in [&auth, client.as_bytes()] {
            out.extend((part.len() as u16).to_be_bytes());
            out.extend(part);
        }
        out.extend(sig);
        BASE64URL_NOPAD.encode(&out)
    }

    fn verify(key: &str, challenge: &[u8; 32], code: &str) -> std::result::Result<(), String> {
        AdminKey::parse(key).unwrap().verify(challenge, code)
    }

    #[test]
    fn a_known_good_es256_assertion_passes() {
        let (sk, key) = authenticator();
        let record = json!({"type": "invite", "chain": "c1", "invite_id": "i1"});
        let d = record_digest(&record);
        assert_eq!(verify(&key, &d, &code(&sk, &good(d), false)), Ok(()));
    }

    fn refused(a: Assertion, tamper: bool) -> String {
        let (sk, key) = authenticator();
        let d = record_digest(&json!({"type": "revoke", "chain": "c1"}));
        verify(&key, &d, &code(&sk, &a, tamper)).unwrap_err()
    }

    #[test]
    fn an_assertion_for_another_record_is_refused() {
        let other = record_digest(&json!({"type": "revoke", "chain": "c2"}));
        assert!(refused(good(other), false).contains("challenge"));
    }

    #[test]
    fn an_assertion_from_another_origin_is_refused() {
        let d = record_digest(&json!({"type": "revoke", "chain": "c1"}));
        let a = Assertion {
            origin: "https://evil.example",
            ..good(d)
        };
        assert!(refused(a, false).contains("origin"));
    }

    #[test]
    fn an_assertion_without_user_verification_is_refused() {
        let d = record_digest(&json!({"type": "revoke", "chain": "c1"}));
        let a = Assertion {
            flags: 0x01,
            ..good(d)
        };
        assert!(refused(a, false).contains("UV"));
    }

    #[test]
    fn an_assertion_for_another_rp_id_is_refused() {
        let d = record_digest(&json!({"type": "revoke", "chain": "c1"}));
        let a = Assertion {
            rp_id: "evil.example",
            ..good(d)
        };
        assert!(refused(a, false).contains("rpIdHash"));
    }

    #[test]
    fn a_high_s_signature_passes() {
        let (sk, key) = authenticator();
        let d = record_digest(&json!({"type": "revoke", "chain": "c1"}));
        let a = Assertion {
            high_s: true,
            ..good(d)
        };
        assert_eq!(verify(&key, &d, &code(&sk, &a, false)), Ok(()));
    }

    #[test]
    fn a_cross_origin_assertion_is_refused() {
        let d = record_digest(&json!({"type": "revoke", "chain": "c1"}));
        let a = Assertion {
            cross_origin: true,
            ..good(d)
        };
        assert!(refused(a, false).contains("cross-origin"));
    }

    #[test]
    fn a_tampered_signature_is_refused() {
        let d = record_digest(&json!({"type": "revoke", "chain": "c1"}));
        assert_eq!(refused(good(d), true), "bad signature");
    }

    #[test]
    fn a_registration_is_not_an_assertion() {
        let d = record_digest(&json!({"type": "revoke", "chain": "c1"}));
        let a = Assertion {
            kind: "webauthn.create",
            ..good(d)
        };
        assert!(refused(a, false).contains("webauthn.get"));
    }

    #[test]
    fn a_passkey_spki_becomes_its_admin_key() {
        let (sk, key) = authenticator();
        let point = sk.verifying_key().to_sec1_point(false);
        let spki = [
            unhex_vec("3059301306072a8648ce3d020106082a8648ce3d030107034200"),
            point.as_bytes().to_vec(),
        ]
        .concat();
        let json = json!({"alg": -7, "publicKey": BASE64URL_NOPAD.encode(&spki)});
        assert_eq!(passkey_admin_key(&json), Ok(key));
        assert!(
            passkey_admin_key(&json!({"alg": -8, "publicKey": BASE64URL_NOPAD.encode(&spki)}))
                .is_err()
        );
    }
}
