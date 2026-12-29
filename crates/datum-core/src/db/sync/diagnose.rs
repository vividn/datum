//! Sync's diagnostics (da-n0ruf): what one copy can tell of a sync problem
//! from its own ops and rows ([`Db::sync_fold_check`]), the repair that
//! needs no peer — a row written again from its ops ([`Db::sync_refold`]) —
//! the repair of an entry whose ops have no row ([`Db::sync_fix_orphans`]),
//! and what a copy holds of an entry, for two copies to compare
//! ([`Db::sync_digest`], [`Db::sync_held`]). Nothing here sends an op, and
//! only that repair signs one: an ordinary `delete`.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use super::chain::{Chain, CHAIN_HID};
use super::{
    add, blockers, canonical_json, conflicts_of, derived, device, entry_from, fetch_by_hid, fold,
    has_ops, held, hex, hidden_by, met, ops_of, read_only, rederive, refold, refresh_conflicts,
    release, row, shared_rows, Op, FOLD_RULE,
};
use crate::db::insert::as_stored;
use crate::db::row_mapper::row_to_entry;
use crate::db::tombstone::soft_delete_in_tx;
use crate::db::{busy, Db, WriteBatch};
use crate::entry::Entry;
use crate::error::{DatumError, Result};
use crate::history::ChangeKind;

/// How many rows a refold writes a transaction, so the write lock is
/// another's between them (da-8i7f0).
const REFOLD_CHUNK: usize = 256;

/// How many [`REFOLD_CHUNK`]s a command refolds after its own work
/// (da_c0irki57): a short-lived process leaves the rest to the next.
pub const REFOLD_AFTER_A_COMMAND: usize = 2;

/// The rule [`CANDIDATES`] was last read against: a bump of [`FOLD_RULE`]
/// past it refolds every row until someone reads the bump and widens the
/// filter or says it needs none (`the_refold_candidates_are_reviewed`).
pub(super) const CANDIDATES_REVIEWED: u32 = 10;

/// The rows a fold-rule refold reads, after `?1` in hid order, `?2` of them
/// (da-iy7q3ir1): a row superseded or superseding, one with more than one
/// create (a body naming `"create":` at all: a data key so named only widens
/// it), one with a `restore`, one sharing a slug with another hid in `ops`.
/// Any other entry is one row of a create and plain edits, with no row
/// merged into it, which [`fold_check`] reads as `fold` of its own ops and
/// their `contention`. Rule by rule, why such a row folds the same:
/// A copy stamped before rule 1, or not at all, may have merged a kit's spec
/// otherwise: read whole, never narrowed; one stamped 1 or later is. 2: two creates' agreeing value, and a merged entry's slug.
/// 3, 4, 5: which rows a create meets (`met`, `Presence::meets`), rows that
/// held one slug. 6: what a `restore` saw. 7: rows merged into a merged row.
/// 8: a row superseded by a tombstone, its instant alone shared.
/// 9: which ops the chain admits (sessions, §4.2), which no row's fold reads:
/// a refused op is judged again as the next chain record lands.
/// 10: which ops the chain admits again, as at 9.
/// None changed `fold_into`, nor `contention` over one create and its edits.
const CANDIDATES: &str = "SELECT hid FROM entries WHERE hid > ?1 AND hid IN (
     SELECT hid FROM entries WHERE superseded_by IS NOT NULL
     UNION SELECT superseded_by FROM entries
     UNION SELECT hid FROM ops WHERE applied = 1 AND kind = 'restore'
     UNION SELECT hid FROM ops WHERE applied = 1 AND instr(body, '\"create\":')
            GROUP BY hid HAVING COUNT(*) > 1
     UNION SELECT o.hid FROM ops o JOIN ops p ON p.slug = o.slug AND p.hid != o.hid
            WHERE o.applied = 1 AND p.applied = 1)
   ORDER BY hid LIMIT ?2";

/// The `_meta` key saying a refold's `<rule>:<hid>` mark is of a pass
/// reading [`CANDIDATES`] alone (`1`) or every row (`0`).
const NARROW: &str = "fold_rule_narrow";

/// `_meta` `fold_rule` set to `value`.
fn stamp_rule(value: rusqlite::types::Value) -> WriteBatch {
    let mut stamp = WriteBatch::default();
    stamp.push(
        "INSERT INTO _meta (key, value) VALUES ('fold_rule', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        vec![value],
    );
    stamp
}

/// An entry whose applied ops fold to a row this copy does not hold: the
/// row was dropped and its ops kept, so every copy this one syncs with
/// makes the entry again (da-95y4o).
#[derive(Debug, Clone)]
pub struct Orphan {
    pub hid: String,
    pub slug: String,
    pub field: String,
    /// Its ops, as [`Db::sync_held`] names them.
    pub ops: Vec<Value>,
    /// The slug of a live entry holding an identity its row needs: a row
    /// written again from its ops merges with it, as on every copy holding
    /// both, so [`Db::sync_fix_orphans`] writes it and deletes nothing.
    pub shares: Option<String>,
}

/// A row that is not what its ops fold to: per key that differs
/// ([`row_diff`]), what the row holds and what the ops give.
#[derive(Debug, Clone)]
pub struct Stale {
    pub hid: String,
    pub slug: String,
    pub field: String,
    pub columns: BTreeMap<String, (Value, Value)>,
}

/// An entry a finding names.
#[derive(Debug, Clone)]
pub struct Named {
    pub hid: String,
    pub slug: String,
    pub field: String,
}

/// What a copy's ops and rows say of each other.
#[derive(Debug, Default)]
pub struct FoldCheck {
    /// Entry rows examined, tombstones and superseded rows among them.
    pub entries: usize,
    /// Applied entry ops examined.
    pub ops: usize,
    pub orphans: Vec<Orphan>,
    pub stale: Vec<Stale>,
    /// Rows whose ops fold to nothing this build can store, each with why:
    /// neither checked against the fold nor refolded.
    pub unfoldable: Vec<(Named, String)>,
    /// Rows no op covers, on a copy in a chain. No other copy holds them
    /// until one is signed.
    pub uncovered: Vec<Named>,
    /// Rows superseded by another with rows superseded by them: a merge
    /// reads one step down from a survivor ([`super::merged_into`]), so what
    /// the rows under them hold may show in no entry. Every merge points a
    /// row and what it supersedes at one survivor (da-rglep). A row a
    /// restore brought in and `undo` took back is named too: a restored row
    /// ranks after every other, so it goes under one with what it
    /// supersedes, and `undo` deletes it without moving a row, so no restore
    /// leaves one either.
    pub chained: Vec<Named>,
    /// This copy signs nothing in its chain: a reader, or a member that
    /// signed its departure (da-dsob1).
    pub reader: bool,
}

/// The keys two rows give different values, named as an op names them: a
/// column, or `data.<key>` where both hold an object.
pub fn row_diff(
    a: &Map<String, Value>,
    b: &Map<String, Value>,
) -> BTreeMap<String, (Value, Value)> {
    let at = |m: &Map<String, Value>, k: &str| m.get(k).cloned().unwrap_or(Value::Null);
    let mut out = BTreeMap::new();
    for k in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
        match (at(a, k), at(b, k)) {
            (x, y) if x == y => {}
            (Value::Object(x), Value::Object(y)) if k == "data" => {
                for dk in x.keys().chain(y.keys()).collect::<BTreeSet<_>>() {
                    if x.get(dk) != y.get(dk) {
                        out.insert(format!("data.{dk}"), (at(&x, dk), at(&y, dk)));
                    }
                }
            }
            (x, y) => {
                out.insert(k.clone(), (x, y));
            }
        }
    }
    out
}

/// Every op held for `hid`, in fold order: its id, device, kind, HLC and
/// line, and whether it is applied, waiting or refused.
fn op_lines(conn: &Connection, chain: &Chain, hid: &str) -> Result<Vec<Value>> {
    let mut ops = conn
        .prepare_cached("SELECT body, applied FROM ops WHERE hid = ?1")?
        .query_map(params![hid], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, usize>(1)?))
        })?
        .map(|r| {
            let (body, applied) = r?;
            Ok((Op::parse(&body)?, applied))
        })
        .collect::<Result<Vec<_>>>()?;
    ops.sort_by(|a, b| a.0.order().cmp(&b.0.order()));
    Ok(ops
        .iter()
        .map(|(op, applied)| {
            let held = ["waiting", "applied", "refused"].get(*applied);
            json!({
                "op": format!("{}/{}", op.endpoint, op.seq),
                "device": device(chain, op),
                "kind": op.kind,
                "hlc": op.hlc,
                "raw": op.raw,
                "held": held,
            })
        })
        .collect())
}

/// The slug of a live entry holding an identity the row `r` needs, as the
/// fold would find it ([`blockers`], [`met`]).
fn shares(conn: &Connection, r: Map<String, Value>) -> Result<Option<String>> {
    let Ok(e) = entry_from(r) else {
        return Ok(None);
    };
    let mut found = blockers(conn, &e)?;
    found.extend(met(conn, &e)?);
    Ok(found.into_iter().next().map(|b| b.slug.0))
}

/// [`Db::sync_fold_check_of`]: every entry, or those of `only`.
fn fold_check(conn: &Connection, only: Option<&[String]>) -> Result<FoldCheck> {
    let chain = Chain::load(conn)?;
    // `only` as one JSON array, read by the hid indices; `NULL` is every hid.
    let of = match only {
        Some(_) => "hid IN (SELECT value FROM json_each(?2))",
        None => "?2 IS NULL",
    };
    let only = only.map(serde_json::to_string).transpose()?;
    // A row merges the rows it supersedes ([`derived`]), so its fold is
    // read again with theirs.
    let only = match only {
        Some(hids) => Some(conn.query_row(
            "SELECT json_group_array(hid) FROM (
                 SELECT value AS hid FROM json_each(?1)
                 UNION SELECT superseded_by FROM entries
                  WHERE hid IN (SELECT value FROM json_each(?1)) AND superseded_by IS NOT NULL)",
            params![hids],
            |r| r.get::<_, String>(0),
        )?),
        None => None,
    };
    let mut out = FoldCheck {
        ops: conn.query_row(
            &format!("SELECT COUNT(*) FROM ops WHERE applied = 1 AND hid != ?1 AND {of}"),
            params![CHAIN_HID, only],
            |r| r.get(0),
        )?,
        // In no chain there is no reader, nor in a copy holding no key yet,
        // which is no member; and a read mints no key (da-j50sn).
        reader: chain.exists()
            && match held(conn)? {
                Some((ep, _)) => read_only(conn, &ep)?.is_some(),
                None => false,
            },
        ..FoldCheck::default()
    };
    let rows: Vec<Entry> = conn
        .prepare(&format!(
            "SELECT * FROM entries WHERE {} ORDER BY slug, hid",
            of.replace("?2", "?1")
        ))?
        .query_map(params![only], row_to_entry)?
        .collect::<rusqlite::Result<_>>()?;
    out.entries = rows.len();
    let with = |e: &Entry, conflicts: Option<Value>| {
        let mut r = row(e);
        r.insert("conflicts".into(), conflicts.unwrap_or(Value::Null));
        r
    };
    for e in &rows {
        let named = || Named {
            hid: e.hid.0.clone(),
            slug: e.slug.0.clone(),
            field: e.field.clone(),
        };
        if !has_ops(conn, &e.hid)? {
            if chain.exists() {
                out.uncovered.push(named());
            }
            continue;
        }
        // As the fold is written: storage derives the verb and the content
        // hash from the rest of the row, and a merged row's are not its ops'.
        // A fold that is no row, or one storage refuses, is a finding of its
        // own: not a stale row, and not the end of the check for the rest.
        let folded = match derived(conn, e).and_then(|f| as_stored(&f)) {
            Ok(folded) => with(&folded, conflicts_of(conn, e)?),
            Err(DatumError::Db(e)) => return Err(e.into()),
            Err(why) => {
                out.unfoldable.push((named(), why.to_string()));
                continue;
            }
        };
        let mut columns = row_diff(&with(e, e.conflicts.clone()), &folded);
        if hidden_by(conn, e)?.is_some() {
            columns.insert(
                "superseded_by".into(),
                (json!(e.superseded_by), Value::Null),
            );
        }
        if !columns.is_empty() {
            out.stale.push(Stale {
                hid: e.hid.0.clone(),
                slug: e.slug.0.clone(),
                field: e.field.clone(),
                columns,
            });
        }
    }
    let middles: Vec<Entry> = conn
        .prepare(
            "SELECT DISTINCT m.* FROM entries m JOIN entries c ON c.superseded_by = m.hid
             WHERE m.superseded_by IS NOT NULL
               AND (?1 IS NULL OR m.hid IN (SELECT value FROM json_each(?1)))
             ORDER BY m.slug, m.hid",
        )?
        .query_map(params![only], row_to_entry)?
        .collect::<rusqlite::Result<_>>()?;
    out.chained = middles
        .into_iter()
        .map(|m| Named {
            hid: m.hid.0,
            slug: m.slug.0,
            field: m.field,
        })
        .collect();
    // Applied ops alone: a refused op's entry is gone on purpose (a purged
    // device's), and a waiting op's is not here yet.
    let rowless: Vec<String> = conn
        .prepare(&format!(
            "SELECT DISTINCT hid FROM ops WHERE applied = 1 AND hid != ?1 AND {of}
               AND hid NOT IN (SELECT hid FROM entries) ORDER BY hid"
        ))?
        .query_map(params![CHAIN_HID, only], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for hid in rowless {
        // Edits with no create fold to nothing, and have no row to miss.
        if let Some(r) = fold(&ops_of(conn, &hid)?, None) {
            out.orphans.push(Orphan {
                slug: r["slug"].as_str().unwrap_or_default().into(),
                field: r["field"].as_str().unwrap_or_default().into(),
                ops: op_lines(conn, &chain, &hid)?,
                shares: shares(conn, r)?,
                hid,
            });
        }
    }
    Ok(out)
}

impl Db {
    /// Read this copy's rows against its ops: the entries whose ops fold to
    /// a row it lacks, the rows that are not their ops' fold, and in a chain
    /// the rows no op covers. A copy that applied its ops whole has none of
    /// the first two.
    pub fn sync_fold_check(&self) -> Result<FoldCheck> {
        fold_check(&self.conn, None)
    }

    /// [`Db::sync_fold_check`] of the entries `hids` names alone, rows and
    /// ops: what `datum sync check` reads again (da-3zq6g). `None` is every one.
    /// A refold under this version's rule finishes first (da_c0irki57).
    pub fn sync_fold_check_of(&self, hids: Option<&[String]>) -> Result<FoldCheck> {
        self.refold_for_rule(None)?;
        fold_check(&self.conn, hids)
    }

    /// Write every row that is not its ops' fold again from its ops, and its
    /// `conflicts` with it: what a correct copy holds is unchanged, and no
    /// op is signed, the ops being what every copy already agrees on. The
    /// row as it stood goes to `entry_history`, as a sync's merge does.
    /// Orphans are left as found: [`Db::sync_fix_orphans`] repairs them.
    /// What was found, and what still differs.
    /// The whole database is read before the write lock and after it, and
    /// the lock is held for the stale rows alone (da-8i7f0).
    pub fn sync_refold(&self) -> Result<(FoldCheck, Vec<Stale>)> {
        let found = self.read(|view| fold_check(view.conn(), None))?;
        self.refold_rows(&found.stale)?;
        let left = self.read(|view| fold_check(view.conn(), None))?.stale;
        Ok((found, left))
    }

    /// Write `stale` again from its ops, [`REFOLD_CHUNK`] rows a
    /// transaction. Each is read again under the lock: one that moved since
    /// it was found is written as its ops fold now, and one right by then
    /// is left as it is.
    fn refold_rows(&self, stale: &[Stale]) -> Result<()> {
        self.in_chunks(stale, |tx, s| {
            rederive(tx, &s.hid, ChangeKind::SyncMerge)
                .and_then(|()| refresh_conflicts(tx, &s.hid).map(drop))
                // A stale row hidden under a tombstone: rederiving it
                // leaves the tombstone, which frees it, untouched.
                .and_then(|()| match fetch_by_hid(tx, &s.hid)? {
                    Some(e) => match hidden_by(tx, &e)? {
                        Some(w) => release(tx, &w, ChangeKind::SyncMerge),
                        None => Ok(()),
                    },
                    None => Ok(()),
                })
                .map_err(|e| DatumError::Other(format!("refolding {} ({}): {e}", s.slug, s.hid)))
        })
    }

    /// Repair every entry whose ops this copy holds and has no row for
    /// (da-53whj): its row is written again from its ops, as a sync would.
    /// One a live entry [`Orphan::shares`] an identity with is then merged
    /// with it, as every copy holding both holds them, and no op is signed
    /// (da-t5kxx). Any other is deleted as `datum delete` deletes, so the
    /// `delete` op signed syncs and every copy, one that applied those ops
    /// included, folds the entry to the same tombstone; one whose ops fold
    /// to a tombstone already needs only its row. How many it found.
    pub fn sync_fix_orphans(&self) -> Result<usize> {
        let found = self.read(|view| fold_check(view.conn(), None))?.orphans;
        self.in_chunks(&found, |tx, o| {
            // A row that came back since it was found is no orphan; whether
            // a live entry holds its identity is read again under the lock.
            let shared = match fold(&ops_of(tx, &o.hid)?, None) {
                Some(r) => shares(tx, r)?.is_some(),
                None => return Ok(()),
            };
            if fetch_by_hid(tx, &o.hid)?.is_some() {
                return Ok(());
            }
            refold(tx, &o.hid, ChangeKind::SyncMerge)?;
            if !shared && fetch_by_hid(tx, &o.hid)?.is_some_and(|e| e.deleted_at.is_none()) {
                soft_delete_in_tx(tx, &o.hid, ChangeKind::UserEdit, None)?;
            }
            Ok(())
        })?;
        Ok(found.len())
    }

    /// `each` of `items` under the write lock, [`REFOLD_CHUNK`] a
    /// transaction, so the lock is another's between them (da-8i7f0).
    fn in_chunks<T>(
        &self,
        items: &[T],
        each: impl Fn(&Connection, &T) -> Result<()>,
    ) -> Result<()> {
        for chunk in items.chunks(REFOLD_CHUNK) {
            self.write_with(|tx| chunk.iter().try_for_each(|i| each(tx, i)))?;
        }
        Ok(())
    }

    /// On open: this connection's triggers lowering a newer build's stamp
    /// (da-w13ei, below), and a file with no entries stamped with this rule,
    /// having none to refold. The refold itself is [`Db::refold_for_rule`],
    /// run after the command (da_c0irki57).
    pub(crate) fn fold_rule_at_open(&self) -> Result<()> {
        let unstamped: bool = self.conn.query_row(
            "SELECT NOT EXISTS (SELECT 1 FROM entries)
                AND (SELECT value FROM _meta WHERE key = 'fold_rule') IS NOT ?1",
            [FOLD_RULE.to_string()],
            |r| r.get(0),
        )?;
        if unstamped {
            self.stamp_whole()?;
        }
        for on in ["INSERT", "UPDATE", "DELETE"] {
            self.conn.execute_batch(&format!(
                "CREATE TEMP TRIGGER IF NOT EXISTS fold_rule_on_{on} AFTER {on} ON main.entries
                 BEGIN
                   UPDATE _meta SET value = '{FOLD_RULE}'
                   WHERE key = 'fold_rule' AND CAST(value AS INTEGER) > {FOLD_RULE};
                 END;"
            ))?;
        }
        Ok(())
    }

    /// (da-sqpjt) A copy whose rows were folded under an older
    /// [`FOLD_RULE`], or before there was one — no stamp, or one that is no
    /// number — writes again every row that is not what its ops fold to now,
    /// as `sync refold` does, and stamps the rule in `_meta` `fold_rule`; a
    /// copy on it reads that one row. A stamp newer than this build's is a
    /// newer build's rule, which this one does not fold back to its own; but
    /// a row this connection writes is folded by its rule, so each write
    /// lowers such a stamp to it (da-w13ei, a trigger of this connection's
    /// alone: a daemon or REPL opened before the newer build stamped is
    /// covered too), and the newer build's next refold reads it again.
    /// It goes by hid, [`REFOLD_CHUNK`] rows a transaction, and each stamps
    /// how far it got, `<rule>:<hid>` (da-qlgwc), so it stops anywhere:
    /// `chunks` of them, or with `None` all. That stamp is no number, so a
    /// build of another rule refolds from scratch, and its leading number is
    /// this rule, so an older build's write lowers it as it does a newer
    /// rule's (da-w13ei): what an older build wrote behind the mark is read
    /// again.
    /// It never runs before a person's command (da_c0irki57): the CLI runs
    /// [`REFOLD_AFTER_A_COMMAND`] chunks after it, and what compares this
    /// copy with another (the state hashes, [`Db::sync_digest`],
    /// [`Db::sync_fold_check_of`]) all of it first, since a row not yet
    /// refolded differs from a copy's that is. A row not yet refolded is
    /// what this copy showed before the upgrade.
    /// A refold that fails otherwise is stamped all the same, and why
    /// is [`Db::refold_failed`], for the CLI to say: what it left is
    /// `datum sync check`'s to name. A lock another holds is no failure and
    /// stamps nothing: with `Some(n)` it stops quietly, to go on at the
    /// next call; with `None` it is the caller's error, since what it was to
    /// compare is not yet refolded, and a retry goes on from the mark.
    /// From a numbered stamp of rule 1 on, it reads only [`CANDIDATES`], and
    /// its marks say so in `_meta` [`NARROW`], so a pass resumed stays narrow
    /// (da-iy7q3ir1). A mark of another rule is no number, and reads whole.
    /// How many rows it read.
    pub fn refold_for_rule(&self, chunks: Option<usize>) -> Result<usize> {
        let stamped: Option<String> = self
            .conn
            .query_row("SELECT value FROM _meta WHERE key = 'fold_rule'", [], |r| {
                r.get(0)
            })
            .optional()?;
        let was = stamped.as_ref().and_then(|v| v.parse::<u32>().ok());
        if was >= Some(FOLD_RULE) {
            return Ok(0);
        }
        // The check reads every row (~3 s for 20k on a laptop): not paid
        // by a connection that could not write what it finds.
        if !self.can_write(std::time::Duration::from_millis(100))? {
            return match chunks {
                Some(_) => Ok(0),
                None => Err(DatumError::Other(
                    "the database is locked: its rows could not be refolded under this version's fold rule before comparing them".into(),
                )),
            };
        }
        let mark =
            stamped.and_then(|v| Some(v.strip_prefix(&format!("{FOLD_RULE}:"))?.to_string()));
        // A pass resumed from its mark is as narrow as it began.
        let narrow = CANDIDATES_REVIEWED == FOLD_RULE
            && match mark {
                Some(_) => self
                    .conn
                    .prepare("SELECT 1 FROM _meta WHERE key = ?1 AND value = '1'")?
                    .exists([NARROW])?,
                None => was >= Some(1),
            };
        let mut read = 0;
        let mut from = mark.unwrap_or_default();
        for _ in 0..chunks.unwrap_or(usize::MAX) {
            let refolded = self
                .read(|view| {
                    let hids: Vec<String> = view
                        .conn()
                        .prepare(match narrow {
                            true => CANDIDATES,
                            false => "SELECT hid FROM entries WHERE hid > ?1 ORDER BY hid LIMIT ?2",
                        })?
                        .query_map(params![from, REFOLD_CHUNK], |r| r.get(0))?
                        .collect::<rusqlite::Result<_>>()?;
                    read += hids.len();
                    let found = fold_check(view.conn(), Some(&hids))?;
                    Ok::<_, DatumError>((hids.last().cloned(), found.stale))
                })
                .and_then(|(last, stale)| {
                    let Some(last) = last else {
                        return Ok(None);
                    };
                    // The rows, then the mark: one stopped between them
                    // reads this chunk again, and finds it right.
                    self.refold_rows(&stale)?;
                    let mut stamp = stamp_rule(format!("{FOLD_RULE}:{last}").into());
                    stamp.push(
                        "INSERT INTO _meta (key, value) VALUES (?1, ?2)
                         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                        vec![
                            NARROW.to_string().into(),
                            (narrow as i64).to_string().into(),
                        ],
                    );
                    self.write(&stamp)?;
                    Ok(Some(last))
                });
            match refolded {
                Ok(Some(last)) => from = last,
                Ok(None) => return self.stamp_whole().map(|_| read),
                Err(e) if busy(&e) && chunks.is_some() => return Ok(read),
                Err(e) if busy(&e) => return Err(e),
                Err(e) => {
                    *self.refold_failed.borrow_mut() = Some(e.to_string());
                    return self.stamp_whole().map(|_| read);
                }
            }
        }
        Ok(read)
    }

    /// `_meta` `fold_rule` stamped with this rule, whole.
    fn stamp_whole(&self) -> Result<()> {
        match self.write(&stamp_rule(FOLD_RULE.into())) {
            Err(e) if busy(&e) => Ok(()),
            r => r.map(drop),
        }
    }

    /// The state hash ([`Db::sync_state_hash`]) and, under it, each row's
    /// own by hid: two copies whose state hashes differ find the entries
    /// that differ by comparing these.
    pub fn sync_digest(&self, peer: Option<&str>) -> Result<(String, BTreeMap<String, String>)> {
        self.refold_for_rule(None)?;
        let (rows, _) = shared_rows(&self.conn, None, peer)?;
        let mut sum = [0; 32];
        let digest = rows
            .into_iter()
            .map(|r| {
                let hid = r["hid"].as_str().unwrap_or_default().to_string();
                let h: [u8; 32] = Sha256::digest(canonical_json(&Value::Object(r))).into();
                add(&mut sum, &h, 1);
                (hid, hex(&h))
            })
            .collect();
        Ok((hex(&sum), digest))
    }

    /// What this copy holds of each of `hids`, for a session with `peer` to
    /// compare: `{hid, row, ops}` — the row as the state hash reads it, null
    /// when this copy has none, and every op held for it ([`op_lines`]). A
    /// filtered reader, on either side, is told nothing of an entry outside
    /// its filter.
    pub fn sync_held(&self, peer: Option<&str>, hids: &[String]) -> Result<Vec<Value>> {
        let (rows, filtered) = shared_rows(&self.conn, None, peer)?;
        let chain = Chain::load(&self.conn)?;
        let rows: BTreeMap<&str, &Map<String, Value>> = rows
            .iter()
            .filter_map(|r| Some((r.get("hid")?.as_str()?, r)))
            .collect();
        hids.iter()
            .map(|hid| {
                let row = rows.get(hid.as_str());
                let ops = match row.is_none() && filtered {
                    true => Vec::new(),
                    false => op_lines(&self.conn, &chain, hid)?,
                };
                Ok(json!({ "hid": hid, "row": row, "ops": ops }))
            })
            .collect()
    }
}
