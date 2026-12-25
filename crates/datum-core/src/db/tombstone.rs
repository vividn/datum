//! Soft- and hard-delete paths plus the undo/revert flow that pairs with
//! them. All mutators record a history row inside the same transaction so
//! the audit trail is atomic with the entries change.

use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension};

use crate::entry::Entry;
use crate::error::{DatumError, Result};
use crate::history::{self, ChangeKind};
use crate::time::{now_timestamp, TimestampExt};

use super::insert::apply_entry_state;
use super::lookup::fetch_entry_any;
use super::row_mapper::row_to_entry;
use super::Db;

impl Db {
    /// Clear a tombstone by slug or hid — the inverse of [`Db::soft_delete_entry`].
    /// Errors with `NotFound` if no matching tombstone exists. Records a
    /// `user_edit` history row snapshotting the pre-undelete (tombstoned) state.
    pub fn undelete(&self, slug_or_hid: &str) -> Result<()> {
        self.write_with(|tx| {
            let pre: Option<Entry> = tx
                .query_row(
                    "SELECT * FROM entries
                 WHERE (slug = ?1 OR hid = ?1) AND deleted_at IS NOT NULL
                 LIMIT 1",
                    params![slug_or_hid],
                    row_to_entry,
                )
                .optional()?;
            let pre = match pre {
                Some(e) => e,
                None => return Err(DatumError::NotFound(slug_or_hid.to_string())),
            };
            history::record(tx, &pre, ChangeKind::UserEdit)?;
            // da-4vyw: deleted-ness is hashed, so clearing the tombstone moves
            // the row's content_hash back to its live value. Without this the
            // stored hash disagrees with `expected_content_hash` forever after.
            let mut live = pre.clone();
            live.deleted_at = None;
            let (now, hash) = (now_timestamp().to_rfc3339(), live.expected_content_hash());
            super::past_kit_indexes(tx, || {
                tx.execute(
                    "UPDATE entries SET deleted_at = NULL, modify_time = ?2, content_hash = ?3
                 WHERE hid = ?1",
                    params![pre.hid, now, hash],
                )
            })?;
            super::sync::emit(tx, Some(&pre), &pre.hid, ChangeKind::UserEdit)
        })
    }

    /// Hard-delete an entry by hid — not slug, which a keep-both pair
    /// shares. Returns Err(NotFound) if no rows affected. Bypasses the
    /// soft-delete tombstone — used by tests and admin paths that need the
    /// row physically gone.
    pub fn delete_entry(&self, hid: &str) -> Result<()> {
        let affected = self
            .conn
            .execute("DELETE FROM entries WHERE hid = ?1", params![hid])?;
        if affected == 0 {
            Err(DatumError::NotFound(hid.to_string()))
        } else {
            Ok(())
        }
    }

    /// Soft-delete an entry by slug or hid (tombstone).
    ///
    /// Sets `deleted_at` to now; read paths that care about soft-delete (such
    /// as `get_active_state`) will ignore tombstoned rows. Errors if no row
    /// matches. If the row is already tombstoned, the tombstone is refreshed.
    /// Records a `user_edit` history row capturing the pre-delete state so
    /// `datum undo` can restore it by reverting to the prior version.
    pub fn soft_delete_entry(&self, slug_or_hid: &str) -> Result<()> {
        self.soft_delete_entry_as(slug_or_hid, ChangeKind::UserEdit)
    }

    /// [`Db::soft_delete_entry`] with the history row's `change_kind` chosen by
    /// the caller. `undo` of a just-created entry is a delete, and it tags the
    /// row [`ChangeKind::Undo`] so `redo` can see that the newest step was an
    /// undo and step forward again (da-s6no).
    pub fn soft_delete_entry_as(&self, slug_or_hid: &str, kind: ChangeKind) -> Result<()> {
        self.soft_delete_entries(&[slug_or_hid], kind, None, false)
            .map(drop)
    }

    /// Soft-delete every one of `ids` (slugs or hids) or, on the first
    /// failure, none, which names its entry where there are several. `comment`
    /// is appended to each row's `data.comment` (da-ult68, `delete -c`), and
    /// `drop_specs` takes the bare spec of each field left with no live entry
    /// along (da-elv6d). Returns the tombstoned rows, the specs last.
    pub fn soft_delete_entries(
        &self,
        ids: &[&str],
        kind: ChangeKind,
        comment: Option<&str>,
        drop_specs: bool,
    ) -> Result<Vec<Entry>> {
        self.write_with(|tx| {
            let mut dead = Vec::with_capacity(ids.len());
            for id in ids {
                dead.push(soft_delete_in_tx(tx, id, kind, comment).map_err(|e| {
                    if ids.len() == 1 {
                        return e;
                    }
                    let name = fetch_entry_any(tx, id).map_or(id.to_string(), |e| e.slug.0);
                    DatumError::Other(format!("{name}: {e}"))
                })?);
            }
            if drop_specs {
                let fields: BTreeSet<String> = dead.iter().map(|e| e.field.clone()).collect();
                for field in fields {
                    if let Some(spec) = self.orphaned_bare_spec(&field)? {
                        dead.push(soft_delete_in_tx(tx, &spec.hid, kind, None)?);
                    }
                }
            }
            Ok(dead)
        })
    }

    /// Revert an entry to the state it held at a prior version, resolving
    /// `hid_or_slug` through `entries.hid` / `entries.slug` (including
    /// tombstoned rows). Records the undo as a new `Undo` history row whose
    /// snapshot is the pre-revert state.
    ///
    /// Returns the restored [`Entry`]. Errors [`DatumError::NotFound`] if
    /// the entry or the target version doesn't exist.
    pub fn revert_entry_to(&self, hid_or_slug: &str, target_version: u32) -> Result<Entry> {
        self.revert_entry_to_as(hid_or_slug, target_version, ChangeKind::Undo)
    }

    /// [`Db::revert_entry_to`] with the history row's `change_kind` chosen by
    /// the caller — [`ChangeKind::Undo`] for a step back, [`ChangeKind::Redo`]
    /// for the step forward that takes it back (da-s6no). The mechanics are
    /// identical; only the label on the new row differs, and that label is what
    /// tells `redo` whether anything lies ahead.
    pub fn revert_entry_to_as(
        &self,
        hid_or_slug: &str,
        target_version: u32,
        kind: ChangeKind,
    ) -> Result<Entry> {
        self.write_with(|tx| revert_in_tx(tx, hid_or_slug, target_version, kind))
    }

    /// Revert `current` to `target`, the entry at a version of the history
    /// its ops make ([`Db::versions`]) — `revert --to-version`, whose number
    /// is the one `datum history` prints (da-s4erq).
    pub fn revert_entry_to_state(&self, current: &Entry, target: &Entry) -> Result<Entry> {
        self.write_with(|tx| revert_to(tx, current, target, ChangeKind::Revert))
    }
}

/// Transaction-free body of [`Db::revert_entry_to_as`]: reverts inside
/// whatever transaction `conn` already has open, so a bare `undo` / `redo`
/// moves every entry of one stack step in one commit (da-pxsa8).
pub fn revert_in_tx(
    conn: &Connection,
    hid_or_slug: &str,
    target_version: u32,
    kind: ChangeKind,
) -> Result<Entry> {
    // Resolve the current row (live or tombstoned) to pin down the hid.
    let current = fetch_entry_any(conn, hid_or_slug)?;

    // Resolve the target state. State at version 1 = v1.snapshot;
    // state at version N>1 = v(N+1).snapshot if recorded, else the
    // current live row when N is the latest version.
    let target_state =
        history::state_at_version(conn, &current.hid, target_version, Some(&current))?.ok_or_else(
            || {
                DatumError::NotFound(format!(
                    "version {target_version} for entry {}",
                    current.hid
                ))
            },
        )?;
    revert_to(conn, &current, &target_state, kind)
}

/// Write `target` over `current`, the same entry, as a `kind` step.
fn revert_to(
    conn: &Connection,
    current: &Entry,
    target: &Entry,
    kind: ChangeKind,
) -> Result<Entry> {
    make_room(conn, current, target, kind)?;
    // Record the pre-revert state as the new history row, tagged with the
    // step that is about to happen.
    history::record(conn, current, kind)?;

    // Apply the target state to the live entries row. This covers
    // unchanged-slug updates as well as flipping `deleted_at` back and
    // forth — the snapshot drives every mutable column, including the
    // tombstone.
    apply_entry_state(conn, target)?;
    super::sync::emit(conn, Some(current), &current.hid, kind)?;

    fetch_entry_any(conn, &target.hid)
}

/// Make room for `target` on its identity. A step putting it back on one a
/// live row took since is refused, naming that row, where the write met the
/// UNIQUE index raw: an old name logged again after a rename, a retime or
/// `update field=` moved the entry off it (da-ftls7). A deleted row there has
/// its slug moved aside, `<slug>~<hid>`, as a signed `kind` step (da-bvqhf):
/// its stretch at the slug began knowing the entry, so the fold reads its
/// leaving as no meeting (`met` in `sync.rs`, da-8mh8i), and every copy
/// restores the entry. A row merged into another (`superseded_by`) shares its
/// slug by design, outside the UNIQUE index, and is never refused.
fn make_room(conn: &Connection, current: &Entry, target: &Entry, kind: ChangeKind) -> Result<()> {
    if current.superseded_by.is_some() {
        return Ok(());
    }
    let held = super::sync::blockers(conn, target)?;
    for live in held.iter().filter(|h| h.deleted_at.is_none()) {
        // One sharing only the instant, which the fold sets aside under it
        // on every copy, it sets aside here first (da_smo44x5e): a pointer,
        // no content, so no history; `emit`'s refold of `target` refreshes
        // the conflicts of every row under it.
        let under = live.slug != target.slug
            && super::sync::rank(conn, target)? < super::sync::rank(conn, live)?;
        if !under {
            return Err(DatumError::Duplicate(format!(
                "cannot put {} back at {}: entry {} holds it now; delete or retime that one first",
                target.hid, target.slug, live.hid
            )));
        }
    }
    for held in held {
        match held.deleted_at {
            Some(_) => move_aside(conn, &held, kind)?,
            None => {
                super::past_kit_indexes(conn, || {
                    conn.execute(
                        "UPDATE entries SET superseded_by = ?2 WHERE hid = ?1",
                        rusqlite::params![held.hid, target.hid],
                    )
                })?;
            }
        }
    }
    Ok(())
}

/// Move a deleted row's slug aside, `<slug>~<hid>`, as a signed `kind` step:
/// the UNIQUE index holds a tombstone's slug too.
pub(super) fn move_aside(conn: &Connection, held: &Entry, kind: ChangeKind) -> Result<()> {
    let mut aside = held.clone();
    aside.slug.0 = format!("{}~{}", held.slug, held.hid);
    history::record(conn, held, kind)?;
    apply_entry_state(conn, &aside)?;
    super::sync::emit(conn, Some(held), &held.hid, kind)
}

/// Put each member of a step back as it was before its action, as `kind` rows,
/// returning each entry it moved, before and after. Rows only edited go back
/// last written first, so a shift's never meet on the way (da_b9tk7q08); an
/// action that created one too keeps its order, which a merge restore's needs.
pub fn take_back_in_tx(
    conn: &Connection,
    mut members: Vec<(crate::undo_log::Member, Entry)>,
    kind: ChangeKind,
) -> Result<Vec<(Entry, Entry)>> {
    let edits_only = members.iter().all(|(m, _)| m.first > 1);
    if edits_only {
        members.reverse();
    }
    let mut steps = Vec::new();
    // A row refused its slug because another took it in this command
    // goes back once that one has left it, by the end (da-icna7).
    let mut held = Vec::new();
    for (member, current) in members {
        let after = if member.first > 1 {
            match revert_in_tx(conn, &member.hid, member.first - 1, kind) {
                Err(DatumError::Duplicate(_)) => {
                    held.push((member, current));
                    continue;
                }
                after => after?,
            }
        } else if current.deleted_at.is_none() {
            // The action created it: before it, there was nothing.
            soft_delete_in_tx(conn, &member.hid, kind, None)?;
            fetch_entry_any(conn, &member.hid)?
        } else {
            continue;
        };
        steps.push((current, after));
    }
    for (member, current) in held {
        let after = revert_in_tx(conn, &member.hid, member.first - 1, kind)?;
        steps.push((current, after));
    }
    if edits_only {
        steps.reverse();
    }
    Ok(steps)
}

/// Transaction-free body of [`Db::soft_delete_entry_as`]: tombstones inside
/// whatever transaction `conn` already has open, so a replace restore
/// (`Db::replace_entries`) deletes in the same commit as it writes, and a
/// stack step in the same commit as the rest of the step.
pub fn soft_delete_in_tx(
    conn: &Connection,
    slug_or_hid: &str,
    kind: ChangeKind,
    comment: Option<&str>,
) -> Result<Entry> {
    let pre = fetch_entry_any(conn, slug_or_hid)?;
    // da-ult68: a reason is written onto the row, so an undo must revert
    // through history rather than `undelete`, which keeps `data`. A row with
    // no trail gets its pre-delete state as v1 from `history::record`.
    history::record(conn, &pre, kind)?;
    let now = now_timestamp();
    // da-4vyw: a tombstone must not hash identically to the live row it
    // replaced — that equality is what would authorise a silent dedupe
    // of a deletion against its own original. Rehash with the deleted
    // marker set (the marker, not the instant — see `HashInputs`).
    let mut dead = pre.clone();
    dead.deleted_at = Some(now);
    if let Some(c) = comment {
        let data = dead.data.get_or_insert_with(|| serde_json::json!({}));
        if let Some(obj) = data.as_object_mut() {
            let slot = obj
                .entry("comment")
                .or_insert_with(|| serde_json::json!([]));
            if !slot.is_array() {
                *slot = serde_json::Value::Array(vec![slot.take()]);
            }
            if let Some(a) = slot.as_array_mut() {
                a.push(c.into());
            }
        }
    }
    let (when, hash) = (now.to_rfc3339(), dead.expected_content_hash());
    let data = dead.data.as_ref().map(|v| v.to_string());
    // Cached: preparing an UPDATE of `entries` compiles every trigger on
    // it, and a step deleting 20,000 rows paid that 20,000 times (da-q9z2e).
    super::past_kit_indexes(conn, || {
        conn.prepare_cached(
            "UPDATE entries SET deleted_at = ?1, modify_time = ?1, content_hash = ?3, data = ?4
             WHERE hid = ?2",
        )?
        .execute(params![when, pre.hid, hash, data])
    })?;
    super::sync::emit(conn, Some(&pre), &pre.hid, kind)?;
    Ok(dead)
}
