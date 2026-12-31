//! Soft- and hard-delete paths plus the undo/revert flow that pairs with
//! them. All mutators record a history row inside the same transaction so
//! the audit trail is atomic with the entries change.

use std::collections::{BTreeSet, HashSet};

use rusqlite::{params, Connection};

use crate::entry::Entry;
use crate::error::{DatumError, Result};
use crate::history::{self, ChangeKind};
use crate::ids::Hid;
use crate::time::{now_timestamp, TimestampExt};

use super::insert::apply_entry_state;
use super::lookup::fetch_entry_any;
use super::Db;

/// Entries before and after a step.
pub type Steps = Vec<(Entry, Entry)>;

impl Db {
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
                    let name = fetch_entry_any(tx, id).map_or(id.to_string(), |e| e.slug.0);
                    naming(ids.len() > 1, &name, e)
                })?);
            }
            if drop_specs {
                let specs = self.drop_bare_specs_in_tx(tx, &dead, kind)?;
                dead.extend(specs);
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
        self.write_with(|tx| revert_in_tx(tx, hid_or_slug, target_version, ChangeKind::Undo))
    }

    /// Step each entry back to its previous state, or to the one given beside
    /// it, or on the first refusal none, which names its entry where there are
    /// several (da_2rufdleg). The bare spec of a field left with no live entry
    /// goes along (da-elv6d). Returns each entry before and after, in the
    /// order given, and the specs dropped.
    pub fn revert_entries(
        &self,
        entries: Vec<(Hid, Option<Entry>)>,
    ) -> Result<(Steps, Vec<Entry>)> {
        let kind = ChangeKind::Revert;
        let several = entries.len() > 1;
        self.write_with(|tx| {
            let mut waiting: HashSet<Hid> = entries.iter().map(|(hid, _)| hid.clone()).collect();
            let mut left = Vec::with_capacity(entries.len());
            for (nth, (hid, to)) in entries.into_iter().enumerate() {
                let target = match to {
                    Some(to) => to,
                    None => previous_state(tx, &fetch_entry_any(tx, &hid)?)?,
                };
                left.push((nth, target));
            }
            let mut steps = Vec::with_capacity(left.len());
            // A step onto the place of an entry still to step waits for it to
            // leave. Those waiting go the other way round next, so a shift
            // takes two rounds in either order; a round that moves none
            // writes them as they come, or is refused.
            let mut stuck = false;
            while !left.is_empty() {
                let round = left.len();
                let mut held = Vec::new();
                for (nth, target) in left {
                    let blockers = super::sync::blockers(tx, &target)?;
                    if !stuck && blockers.iter().any(|b| waiting.contains(&b.hid)) {
                        held.push((nth, target));
                        continue;
                    }
                    let before = fetch_entry_any(tx, &target.hid)?;
                    let after = revert_to(tx, &before, &target, kind)
                        .map_err(|e| naming(several, &before.slug, e))?;
                    waiting.remove(&target.hid);
                    steps.push((nth, (before, after)));
                }
                stuck = held.len() == round;
                held.reverse();
                left = held;
            }
            steps.sort_by_key(|(nth, _)| *nth);
            let steps: Steps = steps.into_iter().map(|(_, step)| step).collect();
            for (before, after) in &steps {
                super::insert::refuse_moved_after_finish(tx, before, after)
                    .map_err(|e| naming(several, &before.slug, e))?;
            }
            let dead = steps
                .iter()
                .filter(|(before, after)| before.deleted_at.is_none() && after.deleted_at.is_some())
                .map(|(_, after)| after);
            let specs = self.drop_bare_specs_in_tx(tx, dead, kind)?;
            Ok((steps, specs))
        })
    }

    /// Tombstone the bare spec of each field of `dead` left with no live entry
    /// (da-elv6d), returning them.
    fn drop_bare_specs_in_tx<'a>(
        &self,
        tx: &Connection,
        dead: impl IntoIterator<Item = &'a Entry>,
        kind: ChangeKind,
    ) -> Result<Vec<Entry>> {
        let fields: BTreeSet<&str> = dead.into_iter().map(|e| e.field.as_str()).collect();
        let mut specs = Vec::new();
        for field in fields {
            if let Some(spec) = self.orphaned_bare_spec(field)? {
                specs.push(soft_delete_in_tx(tx, &spec.hid, kind, None)?);
            }
        }
        Ok(specs)
    }
}

/// An entry's refusal in a write over `several`, naming it.
pub(super) fn naming(several: bool, name: &str, e: DatumError) -> DatumError {
    match several {
        true => DatumError::Other(format!("{name}: {e}")),
        false => e,
    }
}

/// The state one step back along an entry's trail. With no prior version, a
/// tombstone comes back (a legacy one, say, imported without history) and a
/// live entry that is only its create is deleted.
fn previous_state(conn: &Connection, current: &Entry) -> Result<Entry> {
    if let Some(n @ 2..) = history::latest_version(conn, &current.hid)? {
        return state_at(conn, current, n - 1);
    }
    let now = now_timestamp();
    Ok(Entry {
        deleted_at: current.deleted_at.is_none().then_some(now),
        modify_time: now,
        ..current.clone()
    })
}

/// `current` as `version` of its recorded history left it.
fn state_at(conn: &Connection, current: &Entry, version: u32) -> Result<Entry> {
    history::state_at_version(conn, &current.hid, version, Some(current))?
        .ok_or_else(|| DatumError::NotFound(format!("version {version} for entry {}", current.hid)))
}

/// Transaction-free body of [`Db::revert_entry_to`]: reverts inside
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

    let target_state = state_at(conn, &current, target_version)?;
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
) -> Result<Steps> {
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
