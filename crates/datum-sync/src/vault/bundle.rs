//! The sync vault's bundles (docs/sync-vault.md §1.1-§1.4, da-l5xn9): what
//! one holds, where it is put, and a copy's pull and push of a chain's
//! folder, over any [`VaultStore`].
//!
//! **The folder.** Every name but a bundle's own is hidden behind `N(x)`,
//! the first 16 bytes, as hex, of HMAC-SHA-256 under the chain's names key.
//! A bundle is `N(chain)/N(audience)/N(endpoint)/<ulid>.dmb`, under the
//! endpoint that wrote it, never overwritten (`put_new`); the chain's
//! `vault_key` records are `N(chain)/keys/<record digest>.json`, each its
//! signed op line, so a copy holding nothing of the chain opens its key.
//!
//! **A bundle** is a header, one line of JSON in the clear (`v`, `chain`,
//! `audience`, `epoch`, `by`, `name`, `eph`), then the body: [`cipher`]'s
//! seal of a gzip of JSON lines to the audience's epoch, the header its
//! associated data (§2.6). The first
//! line names the chain, the audience and the writer, and hints at what the
//! bundle covers, per endpoint its first and last seq; it is never believed.
//! The rest are ops as `db ops export` prints them, signature whole, and the
//! lines that are no op signed by the writer (core's `vault_round`).
//!
//! **Pull** lists every page, from the first to the one with no next
//! cursor, opens the `keys/` records sealed to this copy that its chain does
//! not hold yet, and diffs the names under each audience it holds a key of
//! against `vault_seen`: a new name is opened, a name gone drops its
//! covers, and a name kept `again` is read again once what it waits on has
//! moved (a chain record landed, or the copy holds more of a `purged` run's
//! endpoint), in the round after the one that moved it, within the same
//! pull. A bundle sealed to a key not here yet waits on the chain: the
//! member that seals it the key writes the record as its next op. Its cursor pages through
//! one listing and is never kept: a [`super::LocalStore`]'s is «the names
//! after this one», so a kept one would never see a later bundle whose path
//! sorts before it, a new endpoint's. A change feed, Dropbox's
//! `list_folder/continue`, is a later optimization; the trait offers none,
//! nor has S3. Every bundle opened goes into one round of the apply. A
//! bundle sealed to an epoch whose key this copy does not hold yet is kept
//! `again`, covering nothing, and opened by a pull once the key is here.
//!
//! **A torn listing.** A listing is not a snapshot: names may change between
//! its pages. A pull can miss a name put before its place, which the next
//! pull finds, and keep a name deleted after its place passed, whose covers
//! the vector then still counts. It never invents one. Missing a name
//! under-reports, which costs an upload again. Keeping a dead one
//! over-reports, which is safe only while what it covered is still in the
//! store: compaction must write its snapshot before it deletes what the
//! snapshot replaces, and a deletion that keeps nothing (a purge, an erase,
//! a removal) can over-report for one pull. **Here nothing acts on the
//! vector but push**, where over-reporting delays an upload by one pull and
//! loses nothing, since the copy still holds the ops. Anything later that
//! prunes or acknowledges by the vector needs two listings in a row that
//! agree, or a tombstone name left where the removed bundle was.
//!
//! **Push** comes after a pull, to each audience (§2.1): from the vault's
//! vector of it, the seqs from 1 that the covers of its names hold with
//! none missing, the ops a session would send that vector, `all` unfiltered
//! and a filtered holder's audience through its filter; a copy that relays
//! nothing sends its own alone (`Role::relays`), and into an audience it
//! holds no key of, so cannot read, all of them again (§1.3). A reader
//! pushes nothing. A round is cut into bundles of at most 4 MiB of
//! plaintext, and rounds go on while full.
//!
//! **Which key** (§2.3): the audience's epoch `Chain::vault_epoch`
//! chooses, which a full member makes where there is none, sealed to every
//! holder, and any other copy waits for. Never one opened from `keys/`
//! alone, which decrypts and nothing more: the folder is writable by any
//! holder of its token. But a `keys/` record its fold has not taken, signed
//! by an endpoint it holds as a live full member and newer than any record
//! of the audience it holds, is a removal it has not heard of: it pushes
//! nothing there, and says so. Any other record there stops nothing, and is
//! named, unverified. A full member seals each epoch it holds to a new
//! holder, and puts every record the fold took in `keys/`.
//!
//! **Sizes.** At most one round (8,192 ops) and 4 MiB of plaintext a
//! bundle. A bundle over 16 MiB is not read, and a pull stops once its new
//! bundles reach 64 MiB, the rest waiting for the next. The trait's listing
//! says no size, so a bundle is measured as it is got.
//!
//! **Test-only until it joins Easy Sync** (da-zi3ix, §1.6): this module is
//! `#[cfg(test)]`, so no datum that runs builds a bundle yet.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Result};
use datum_core::db::account::hmac_sha256;
use datum_core::db::chain::{vault_key_signed, VaultSecret};
use datum_core::db::vault_round::{Covers, Opened, VaultApplied};
use datum_core::db::Db;
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use serde_json::{json, Value};

use super::cipher::{self, Seal, Unopened};
use super::{VaultError, VaultStore};

/// How much a bundle and a pull may hold.
pub(crate) struct Limits {
    /// Ops a bundle holds: the wire crate's `ROUND`.
    pub round: usize,
    /// Bytes of a bundle's lines before gzip.
    pub plain: usize,
    /// Bytes of a bundle got, the most read.
    pub bundle: usize,
    /// Bytes of new bundles one pull reads.
    pub pull: usize,
}

pub(crate) const LIMITS: Limits = Limits {
    round: 8192,
    plain: 4 << 20,
    bundle: 16 << 20,
    pull: 64 << 20,
};

/// A chain's folder in a store, as one copy reads and writes it.
pub(crate) struct Vault<'a, S> {
    pub store: &'a S,
    /// The chain's names key.
    pub names: [u8; 32],
    pub chain: String,
    pub limits: Limits,
}

/// What a pull did.
#[derive(Debug, Default)]
pub(crate) struct Pulled {
    pub opened: usize,
    pub applied: VaultApplied,
    /// Each bundle not read, and a pull cut short, in words.
    pub refused: Vec<String>,
}

/// What a push did: the names put, and in words each audience it pushed
/// nothing to and why, and each `keys/` record it believed nothing of.
#[derive(Debug, Default)]
pub(crate) struct Pushed {
    pub put: Vec<String>,
    pub said: Vec<String>,
}

/// The most a `keys/` file read may be: one record is under 2 KiB.
const MAX_KEY_FILE: usize = 64 << 10;

/// The most pages one pull lists: millions of names, far past what
/// compaction (§1.5) leaves a folder.
const MAX_PAGES: usize = 10_000;

impl<S: VaultStore> Vault<'_, S> {
    /// `N(x)`: the first 16 bytes, as hex, of HMAC-SHA-256 under the names key.
    fn n(&self, x: &str) -> String {
        hmac_sha256(&self.names, x.as_bytes())[..16]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Where an audience's bundles are, ending in `/`.
    fn folder(&self, audience: &str) -> String {
        format!("{}/{}/", self.n(&self.chain), self.n(audience))
    }

    /// Where the chain's `vault_key` records are, ending in `/`.
    fn keys(&self) -> String {
        format!("{}/keys/", self.n(&self.chain))
    }

    /// A bundle's name split into its audience's folder, its writer's
    /// `N(endpoint)` and its ULID, if `name` is one.
    fn parts<'n>(&self, name: &'n str) -> Option<(&'n str, &'n str, &'n str)> {
        let rest = name.strip_prefix(&format!("{}/", self.n(&self.chain)))?;
        let (audience, rest) = rest.split_once('/')?;
        let (by, file) = rest.split_once('/')?;
        let ulid = file.strip_suffix(".dmb")?;
        let named = audience.len() == 32 && audience.bytes().all(|b| b.is_ascii_hexdigit());
        let folder = &name[..name.len() - rest.len()];
        (named && !ulid.contains('/')).then_some((folder, by, ulid))
    }

    /// Every name the store lists, from the first page to the last.
    fn list(&self) -> Result<BTreeSet<String>> {
        let mut listed = BTreeSet::new();
        let mut cursor = None;
        for pages in 1.. {
            // A store whose listing never ends stops the pull, not hangs it.
            if pages > MAX_PAGES {
                bail!("the vault's listing ran past {MAX_PAGES} pages: this pull stopped");
            }
            let (page, next) = self.store.list(cursor.as_deref())?;
            listed.extend(page);
            match next {
                Some(c) => cursor = Some(c),
                None => break,
            }
        }
        Ok(listed)
    }

    /// The `keys/` files `listed` names whose records this copy's chain has
    /// not taken: each name and its line.
    fn key_files(&self, db: &Db, listed: &BTreeSet<String>) -> Result<Vec<(String, String)>> {
        let held: BTreeSet<String> = (db.vault_key_lines()?.into_iter())
            .map(|(digest, _)| format!("{}{digest}.json", self.keys()))
            .collect();
        let mut files = Vec::new();
        for name in listed.iter().filter(|n| n.starts_with(&self.keys())) {
            if held.contains(name) {
                continue;
            }
            match self.store.get(name) {
                Ok(b) if b.len() <= MAX_KEY_FILE => {
                    files.push((name.clone(), String::from_utf8_lossy(&b).into_owned()));
                }
                Ok(_) | Err(VaultError::NotFound(_)) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(files)
    }

    /// The epochs' secrets this copy opens: its chain's, and the `keys/`
    /// files', which decrypt and nothing more.
    fn secrets(
        &self,
        db: &Db,
        files: &[(String, String)],
    ) -> Result<BTreeMap<String, VaultSecret>> {
        let lines: Vec<String> = files.iter().map(|(_, l)| l.clone()).collect();
        Ok(db.vault_secrets(&lines)?)
    }

    pub fn pull(&self, db: &Db) -> Result<Pulled> {
        let listed = self.list()?;
        let secrets = self.secrets(db, &self.key_files(db, &listed)?)?;
        // The audiences it holds a key of: the folders it reads.
        let reads: BTreeSet<String> = secrets.values().map(|s| self.folder(&s.audience)).collect();
        let listed: BTreeSet<&String> = (listed.iter())
            .filter(|n| self.parts(n).is_some_and(|(f, ..)| reads.contains(f)))
            .collect();
        let seen = db.vault_seen()?;
        let gone: Vec<String> = seen
            .keys()
            .filter(|n| !listed.contains(*n))
            .cloned()
            .collect();
        db.vault_forget(&gone)?;
        // The names never opened, then those whose wait moved, read again:
        // and again in a round of their own as long as a round moves one.
        let mut new: Vec<String> = listed
            .iter()
            .copied()
            .filter(|n| !seen.contains_key(*n))
            .cloned()
            .collect();
        let (mut p, mut got) = (Pulled::default(), 0);
        loop {
            new.extend(db.vault_again(&secrets.keys().cloned().collect())?);
            if new.is_empty() || !self.round(db, &new, &secrets, &mut got, &mut p)? {
                return Ok(p);
            }
            new.clear();
        }
    }

    /// Get, open and apply `names` as one round, as far as the pull's
    /// ceiling lets `got` go; whether it read them all.
    fn round(
        &self,
        db: &Db,
        names: &[String],
        secrets: &BTreeMap<String, VaultSecret>,
        got: &mut usize,
        p: &mut Pulled,
    ) -> Result<bool> {
        let mut opened = Vec::new();
        let mut whole = true;
        for (i, name) in names.iter().enumerate() {
            let bytes = match self.store.get(name) {
                Ok(b) => b,
                // Deleted since it was listed: as if never listed.
                Err(VaultError::NotFound(_)) => {
                    db.vault_forget(std::slice::from_ref(name))?;
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            if bytes.len() > self.limits.bundle {
                p.refused.push(format!(
                    "{name}: {}, over the {} a bundle may be: not read",
                    mib(bytes.len()),
                    mib(self.limits.bundle)
                ));
                db.vault_keep(name, &Covers::new())?;
                continue;
            }
            // A ceiling: the bundle that would pass it is not opened, and it
            // and the rest wait. One bundle (16 MiB) is under it, so the
            // first always opens.
            if *got + bytes.len() > self.limits.pull {
                p.refused.push(format!(
                    "this pull read {} of new bundles, and {} is the most one reads: {} more wait for the next",
                    mib(*got),
                    mib(self.limits.pull),
                    names.len() - i
                ));
                whole = false;
                break;
            }
            *got += bytes.len();
            match self.open(name, &bytes, secrets) {
                Ok(Ok(o)) => opened.push(o),
                // Its key may yet come, in a record the chain brings.
                Ok(Err(epoch)) => {
                    p.refused.push(format!(
                        "{name}: sealed to a key this copy does not hold yet: read again once it does"
                    ));
                    db.vault_wait(name, &epoch)?;
                }
                Err(why) => {
                    p.refused.push(format!("{name}: {why}"));
                    db.vault_keep(name, &Covers::new())?;
                }
            }
        }
        p.opened += opened.len();
        p.applied.add(db.vault_apply(&opened)?);
        Ok(whole)
    }

    /// A bundle's lines, once its header, its body and its writer agree with
    /// its name: else the epoch it is sealed to, while that key is not here.
    fn open(
        &self,
        name: &str,
        bytes: &[u8],
        secrets: &BTreeMap<String, VaultSecret>,
    ) -> Result<std::result::Result<Opened, String>> {
        let (folder, by, ulid) = self
            .parts(name)
            .ok_or_else(|| anyhow!("no bundle's name"))?;
        let nl = bytes
            .iter()
            .position(|b| *b == b'\n')
            .ok_or_else(|| anyhow!("no header"))?;
        let header = std::str::from_utf8(&bytes[..nl])?;
        let h: Value = serde_json::from_str(header)?;
        let audience = folder
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default();
        let want = json!({
            "v": 1, "chain": self.n(&self.chain), "audience": audience,
            "by": by, "name": ulid,
        });
        for (k, v) in want.as_object().into_iter().flatten() {
            if &h[k] != v {
                bail!("its header's {k} is not its name's");
            }
        }
        let field = |k: &str| h[k].as_str().unwrap_or_default();
        let epoch = field("epoch");
        if secrets
            .get(epoch)
            .is_some_and(|s| self.folder(&s.audience) != folder)
        {
            bail!("sealed to another audience's key");
        }
        let gz = match cipher::open(header, epoch, field("eph"), &bytes[nl + 1..], secrets) {
            Ok(gz) => gz,
            Err(Unopened::NoKey) => return Ok(Err(epoch.to_string())),
            Err(Unopened::Bad(why)) => bail!(why),
        };
        let mut text = String::new();
        // One byte past the cap, so a body over it reads as over it: the
        // decoder's output is bounded here and nowhere else.
        let cap = self.limits.plain as u64 + 1;
        GzDecoder::new(&gz[..])
            .take(cap)
            .read_to_string(&mut text)?;
        if text.len() > self.limits.plain {
            bail!("over the {} a bundle holds", mib(self.limits.plain));
        }
        let mut lines = text.lines();
        let first: Value = serde_json::from_str(lines.next().unwrap_or_default())?;
        let writer = first["by"].as_str().unwrap_or_default();
        let said = first["audience"].as_str().unwrap_or_default();
        if first["chain"] != self.chain.as_str()
            || self.n(writer) != by
            || self.folder(said) != folder
        {
            bail!("its body names another chain, audience or writer than its header");
        }
        Ok(Ok(Opened {
            name: name.to_string(),
            chain: self.chain.clone(),
            writer: writer.to_string(),
            lines: lines.map(String::from).collect(),
        }))
    }

    /// Push what the vault lacks, as far as the last pull read it, to every
    /// audience this copy writes to.
    pub fn push(&self, db: &Db) -> Result<Pushed> {
        let me = db.sync_endpoint_id()?;
        let mut out = Pushed::default();
        let chain = db.sync_chain()?;
        let member = chain.vault_member(&me);
        let writes = chain
            .member(&me)
            .is_some_and(|m| m.revoked.is_none() && m.purged.is_none() && m.role().writes());
        if !writes {
            return Ok(out);
        }
        if member {
            db.vault_seal_new_holders()?;
        }
        let listed = self.list()?;
        let files = self.key_files(db, &listed)?;
        let chain = db.sync_chain()?;
        // The records in `keys/` the fold holds none of, signed by a live
        // full member: a removal not heard of, where newer than its own.
        let mut newer = Vec::new();
        for (name, line) in &files {
            match vault_key_signed(line, &chain.id) {
                // Dated past the clock bound, it pauses nothing (vremya).
                Some(k) if chain.vault_member(&k.endpoint) && k.ahead() => out.said.push(format!(
                    "a key record in the folder dated past this copy's clock: {name}"
                )),
                Some(k) if chain.vault_member(&k.endpoint) => {
                    if !chain.rejected.contains_key(&(k.endpoint.clone(), k.seq)) {
                        newer.push(k);
                    }
                }
                _ => out
                    .said
                    .push(format!("an unverified key record in the folder: {name}")),
            }
        }
        let mut to = Vec::new();
        for audience in chain.vault_audiences() {
            let chain = db.sync_chain()?;
            let held = (chain.vault_keys.iter())
                .filter(|k| k.audience == audience)
                .map(|k| k.place())
                .max();
            let unheard = (newer.iter())
                .filter(|k| k.audience == audience && held.is_none_or(|h| k.place() > h))
                .max_by(|a, b| a.place().cmp(&b.place()));
            if let Some(k) = unheard {
                out.said.push(format!(
                    "{audience}: the folder holds a newer key, {}'s, than this copy: it pushes \
                     nothing there until it holds that key's record",
                    &k.endpoint[..10]
                ));
                continue;
            }
            let epoch = match chain.vault_epoch(&audience) {
                Some(k) => k.clone(),
                None if member => {
                    db.vault_new_epoch(&audience)?;
                    let made = db.sync_chain()?.vault_epoch(&audience).cloned();
                    made.ok_or_else(|| anyhow!("the epoch made for {audience} is not chosen"))?
                }
                None => {
                    out.said.push(format!(
                        "{audience}: no key to write to yet: it waits for a full member to make one"
                    ));
                    continue;
                }
            };
            to.push((audience, epoch.epoch, epoch.public));
        }
        // Each record before any bundle that uses it.
        if member {
            for (digest, line) in db.vault_key_lines()? {
                let name = format!("{}{digest}.json", self.keys());
                match self.store.put_new(&name, line.as_bytes()) {
                    Ok(()) | Err(VaultError::Exists(_)) => {}
                    Err(e) => return Err(e.into()),
                }
            }
        }
        // The audiences it holds a key of, once it made any it lacked.
        let secrets = self.secrets(db, &files)?;
        for (audience, epoch, public) in to {
            let reads = secrets.values().any(|s| s.audience == audience);
            out.put
                .extend(self.push_to(db, &me, &audience, (&epoch, &public), reads)?);
        }
        Ok(out)
    }

    /// Push to `audience` under `epoch`, its id and public key. One this copy
    /// `reads` sends from what its names cover; one it cannot read, all of its
    /// own again (§1.3), and its names are not kept.
    fn push_to(
        &self,
        db: &Db,
        me: &str,
        audience: &str,
        epoch: (&str, &str),
        reads: bool,
    ) -> Result<Vec<String>> {
        let folder = self.folder(audience);
        let (mut put, mut sent) = (Vec::new(), Covers::new());
        loop {
            let mut held = sent.clone();
            let seen = db.vault_seen()?.into_iter();
            for (_, covers) in seen.filter(|(n, _)| reads && n.starts_with(&folder)) {
                for (e, seqs) in covers {
                    held.entry(e).or_default().extend(seqs);
                }
            }
            let lines = db.vault_ops_to(audience, &vector(&held), self.limits.round)?;
            let full = lines.len() >= self.limits.round;
            let mut moved = false;
            for (text, covers) in self.cut(db, me, audience, lines)? {
                // A round of what the vault holds already (a word alone) is
                // not put again.
                let new = covers
                    .iter()
                    .any(|(e, s)| held.get(e).is_none_or(|h| !s.is_subset(h)));
                if new {
                    let name = self.put(me, audience, epoch, &text)?;
                    if reads {
                        db.vault_keep(&name, &covers)?;
                    }
                    for (e, seqs) in covers {
                        sent.entry(e).or_default().extend(seqs);
                    }
                    put.push(name);
                    moved = true;
                }
            }
            if !full || !moved {
                return Ok(put);
            }
        }
    }

    /// `lines` cut into bundles' texts of at most [`Limits::plain`] bytes,
    /// each with what it covers.
    fn cut(
        &self,
        db: &Db,
        me: &str,
        audience: &str,
        mut lines: Vec<String>,
    ) -> Result<Vec<(String, Covers)>> {
        let mut out = Vec::new();
        while !lines.is_empty() {
            let (mut n, mut size) = (0, 0);
            while n < lines.len() && size + lines[n].len() < self.limits.plain {
                size += lines[n].len() + 1;
                n += 1;
            }
            loop {
                if n == 0 {
                    bail!(
                        "a line of {} is over what a bundle holds",
                        mib(lines[0].len())
                    );
                }
                let covers = db.vault_covers(me, &lines[..n])?;
                let text = self.text(me, audience, &covers, &lines[..n]);
                if text.len() <= self.limits.plain {
                    out.push((text, covers));
                    break;
                }
                n -= 1;
            }
            lines.drain(..n);
        }
        Ok(out)
    }

    /// A bundle's lines: the hint, then `lines`.
    fn text(&self, me: &str, audience: &str, covers: &Covers, lines: &[String]) -> String {
        let hint: serde_json::Map<String, Value> = covers
            .iter()
            .filter_map(|(e, s)| Some((e.clone(), json!([s.first()?, s.last()?]))))
            .collect();
        let made = lines
            .iter()
            .filter_map(|l| {
                serde_json::from_str::<Value>(l).ok()?["hlc"]
                    .as_str()
                    .map(String::from)
            })
            .max();
        let first = json!({
            "covers": hint, "made": made, "chain": self.chain, "audience": audience, "by": me,
        });
        std::iter::once(first.to_string())
            .chain(lines.iter().cloned())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Put `text` as a new bundle of `me`'s in `audience`, sealed to
    /// `epoch`, its id and public key; its name.
    fn put(&self, me: &str, audience: &str, epoch: (&str, &str), text: &str) -> Result<String> {
        let ulid = ulid();
        let seal = Seal::to(epoch.0, epoch.1).map_err(|e| anyhow!(e))?;
        let header = json!({
            "v": 1, "chain": self.n(&self.chain), "audience": self.n(audience),
            "epoch": seal.epoch, "by": self.n(me), "name": ulid, "eph": seal.eph,
        })
        .to_string();
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(text.as_bytes())?;
        let body = seal.seal(&header, &gz.finish()?);
        let name = format!("{}{}/{ulid}.dmb", self.folder(audience), self.n(me));
        self.store
            .put_new(&name, &[header.as_bytes(), b"\n", &body].concat())?;
        Ok(name)
    }
}

/// What `covers` holds as a version vector: per endpoint, the highest seq
/// from 1 with none missing.
fn vector(covers: &Covers) -> BTreeMap<String, i64> {
    let head = |seqs: &BTreeSet<i64>| (1..).take_while(|s| seqs.contains(s)).last();
    (covers.iter())
        .filter_map(|(e, seqs)| Some((e.clone(), head(seqs)?)))
        .collect()
}

fn mib(bytes: usize) -> String {
    format!("{:.1} MiB", bytes as f64 / (1 << 20) as f64)
}

/// A ULID: 48 bits of the time in ms and 80 random, in Crockford's base32.
fn ulid() -> String {
    const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let n = (ms << 80) | (rand::random::<u128>() >> 48);
    (0..26)
        .rev()
        .map(|i| ALPHABET[((n >> (5 * i)) & 31) as usize] as char)
        .collect()
}

#[cfg(test)]
mod tests;
