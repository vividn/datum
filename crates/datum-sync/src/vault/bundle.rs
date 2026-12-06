//! The sync vault's bundles (docs/sync-vault.md §1.1-§1.4, da-l5xn9): what
//! one holds, where it is put, and a copy's pull and push of a chain's
//! folder, over any [`VaultStore`].
//!
//! **The folder.** Every name but a bundle's own is hidden behind `N(x)`,
//! the first 16 bytes, as hex, of HMAC-SHA-256 under the chain's names key.
//! A bundle is `N(chain)/N(audience)/N(endpoint)/<ulid>.dmb`, under the
//! endpoint that wrote it, never overwritten (`put_new`).
//!
//! **A bundle** is a header, one line of JSON in the clear (`v`, `chain`,
//! `audience`, `epoch`, `by`, `name`, `eph`), then the body: the [`Cipher`]'s
//! seal of a gzip of JSON lines, the header its associated data. The first
//! line names the chain, the audience and the writer, and hints at what the
//! bundle covers, per endpoint its first and last seq; it is never believed.
//! The rest are ops as `db ops export` prints them, signature whole, and the
//! lines that are no op signed by the writer (core's `vault_round`).
//!
//! **Pull** lists every page, from the first to the one with no next
//! cursor, and diffs the names under the folder against `vault_seen`: a new
//! name is opened, a name gone drops its covers, and a name kept `again` is
//! read again once what it waits on has moved (a chain record landed, or the
//! copy holds more of a `purged` run's endpoint), in the round after the one
//! that moved it, within the same pull. Its cursor pages through
//! one listing and is never kept: a [`super::LocalStore`]'s is «the names
//! after this one», so a kept one would never see a later bundle whose path
//! sorts before it, a new endpoint's. A change feed, Dropbox's
//! `list_folder/continue`, is a later optimization; the trait offers none,
//! nor has S3. Every bundle opened goes into one round of the apply.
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
//! **Push** comes after a pull: from the vault's vector, the seqs from 1
//! that the covers of the names listed hold with none missing, the ops a
//! session would send that vector, unfiltered, the audience `all`; a copy
//! that relays nothing sends its own alone (`Role::relays`). A round is cut
//! into bundles of at most 4 MiB of plaintext, and rounds go on while full.
//!
//! **Sizes.** At most one round (8,192 ops) and 4 MiB of plaintext a
//! bundle. A bundle over 16 MiB is not read, and a pull stops once its new
//! bundles reach 64 MiB, the rest waiting for the next. The trait's listing
//! says no size, so a bundle is measured as it is got.
//!
//! **Test-only until the cipher is** (da-vj9iq, §2): this module is
//! `#[cfg(test)]` and its one [`Cipher`] keeps the body in the clear, so no
//! datum that runs builds a bundle, and none reaches a real store or the
//! `sync` command.

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Result};
use datum_core::db::account::hmac_sha256;
use datum_core::db::vault_round::{Covers, Opened, VaultApplied};
use datum_core::db::Db;
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use serde_json::{json, Value};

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

/// What seals a bundle's body: AES-256-GCM to an audience's epoch, the
/// next bead's (§2). The header names the key; `header` is the line itself,
/// the associated data.
pub(crate) trait Cipher {
    /// The `epoch` and `eph` the header of a new bundle names.
    fn fresh(&self) -> (String, String);
    fn seal(&self, header: &str, plain: &[u8]) -> Vec<u8>;
    fn open(&self, header: &str, sealed: &[u8]) -> std::result::Result<Vec<u8>, String>;
}

/// The seam's one cipher: the body as it is.
pub(crate) struct Clear;

impl Cipher for Clear {
    fn fresh(&self) -> (String, String) {
        ("clear".into(), String::new())
    }
    fn seal(&self, _: &str, plain: &[u8]) -> Vec<u8> {
        plain.to_vec()
    }
    fn open(&self, _: &str, sealed: &[u8]) -> std::result::Result<Vec<u8>, String> {
        Ok(sealed.to_vec())
    }
}

/// A chain's folder in a store, as one copy reads and writes it.
pub(crate) struct Vault<'a, S, C> {
    pub store: &'a S,
    pub cipher: &'a C,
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

const AUDIENCE: &str = "all";

/// The most pages one pull lists: millions of names, far past what
/// compaction (§1.5) leaves a folder.
const MAX_PAGES: usize = 10_000;

impl<S: VaultStore, C: Cipher> Vault<'_, S, C> {
    /// `N(x)`: the first 16 bytes, as hex, of HMAC-SHA-256 under the names key.
    fn n(&self, x: &str) -> String {
        hmac_sha256(&self.names, x.as_bytes())[..16]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Where the audience's bundles are, ending in `/`.
    fn folder(&self) -> String {
        format!("{}/{}/", self.n(&self.chain), self.n(AUDIENCE))
    }

    /// A bundle's name split into its writer's `N(endpoint)` and its ULID,
    /// if `name` is one in the folder.
    fn parts<'n>(&self, name: &'n str) -> Option<(&'n str, &'n str)> {
        let rest = name.strip_prefix(&self.folder())?;
        let (by, file) = rest.split_once('/')?;
        let ulid = file.strip_suffix(".dmb")?;
        (!ulid.contains('/')).then_some((by, ulid))
    }

    pub fn pull(&self, db: &Db) -> Result<Pulled> {
        let mut listed = BTreeSet::new();
        let mut cursor = None;
        for pages in 1.. {
            // A store whose listing never ends stops the pull, not hangs it.
            if pages > MAX_PAGES {
                bail!("the vault's listing ran past {MAX_PAGES} pages: this pull stopped");
            }
            let (page, next) = self.store.list(cursor.as_deref())?;
            listed.extend(page.into_iter().filter(|n| self.parts(n).is_some()));
            match next {
                Some(c) => cursor = Some(c),
                None => break,
            }
        }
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
            .filter(|n| !seen.contains_key(*n))
            .cloned()
            .collect();
        let (mut p, mut got) = (Pulled::default(), 0);
        loop {
            new.extend(db.vault_again()?);
            if new.is_empty() || !self.round(db, &new, &mut got, &mut p)? {
                return Ok(p);
            }
            new.clear();
        }
    }

    /// Get, open and apply `names` as one round, as far as the pull's
    /// ceiling lets `got` go; whether it read them all.
    fn round(&self, db: &Db, names: &[String], got: &mut usize, p: &mut Pulled) -> Result<bool> {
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
            match self.open(name, &bytes) {
                Ok(o) => opened.push(o),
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
    /// its name.
    fn open(&self, name: &str, bytes: &[u8]) -> Result<Opened> {
        let (by, ulid) = self
            .parts(name)
            .ok_or_else(|| anyhow!("no bundle's name"))?;
        let nl = bytes
            .iter()
            .position(|b| *b == b'\n')
            .ok_or_else(|| anyhow!("no header"))?;
        let header = std::str::from_utf8(&bytes[..nl])?;
        let h: Value = serde_json::from_str(header)?;
        let want = json!({
            "v": 1, "chain": self.n(&self.chain), "audience": self.n(AUDIENCE),
            "by": by, "name": ulid,
        });
        for (k, v) in want.as_object().into_iter().flatten() {
            if &h[k] != v {
                bail!("its header's {k} is not its name's");
            }
        }
        let gz = self
            .cipher
            .open(header, &bytes[nl + 1..])
            .map_err(|e| anyhow!(e))?;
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
        if first["chain"] != self.chain.as_str() || self.n(writer) != by {
            bail!("its body names another chain or writer than its header");
        }
        Ok(Opened {
            name: name.to_string(),
            chain: self.chain.clone(),
            writer: writer.to_string(),
            lines: lines.map(String::from).collect(),
        })
    }

    /// Push what the vault lacks, as far as the last pull read it; the names
    /// put.
    pub fn push(&self, db: &Db) -> Result<Vec<String>> {
        let me = db.sync_endpoint_id()?;
        let mut put = Vec::new();
        loop {
            let lines = db.vault_ops(&db.vault_vector()?, self.limits.round)?;
            let full = lines.len() >= self.limits.round;
            let mut held = Covers::new();
            for covers in db.vault_seen()?.into_values() {
                for (e, seqs) in covers {
                    held.entry(e).or_default().extend(seqs);
                }
            }
            let mut moved = false;
            for (text, covers) in self.cut(db, &me, lines)? {
                // A round of what the vault holds already (a word alone) is
                // not put again.
                let new = covers
                    .iter()
                    .any(|(e, s)| held.get(e).is_none_or(|h| !s.is_subset(h)));
                if new {
                    let name = self.put(&me, &text)?;
                    db.vault_keep(&name, &covers)?;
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
    fn cut(&self, db: &Db, me: &str, mut lines: Vec<String>) -> Result<Vec<(String, Covers)>> {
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
                let text = self.text(me, &covers, &lines[..n]);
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
    fn text(&self, me: &str, covers: &Covers, lines: &[String]) -> String {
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
            "covers": hint, "made": made, "chain": self.chain, "audience": AUDIENCE, "by": me,
        });
        std::iter::once(first.to_string())
            .chain(lines.iter().cloned())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Put `text` as a new bundle of `me`'s; its name.
    fn put(&self, me: &str, text: &str) -> Result<String> {
        let ulid = ulid();
        let (epoch, eph) = self.cipher.fresh();
        let header = json!({
            "v": 1, "chain": self.n(&self.chain), "audience": self.n(AUDIENCE),
            "epoch": epoch, "by": self.n(me), "name": ulid, "eph": eph,
        })
        .to_string();
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(text.as_bytes())?;
        let body = self.cipher.seal(&header, &gz.finish()?);
        let name = format!("{}{}/{ulid}.dmb", self.folder(), self.n(me));
        self.store
            .put_new(&name, &[header.as_bytes(), b"\n", &body].concat())?;
        Ok(name)
    }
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
