//! Non-blocking data-integrity warnings queue (`integrity_warnings` table).
//!
//! D5 principle: the system never refuses data entry. When a user logs
//! something inconsistent on this device — a `start` on a field that's
//! already open, a `stop` for a field with no open block, two overlapping
//! `block`s — both entries land in the `entries` table and a pending row
//! is filed here for later review.
//!
//! These are each copy's *local* findings. Cross-device sync conflicts are
//! not here: the sync fold derives them from the ops into the entry's own
//! `conflicts` column, so every copy holding the same ops agrees on them
//! (da-05rkv). Two rows claiming one identity are both kept, the loser
//! marked with `superseded_by` on `entries` (da-uxgv), and their clash shows
//! in the survivor's `conflicts`.
//!
//! Detection runs post-insert (see [`detect_for_entry`]) and the queue
//! is reported by `datum check`. Warnings clear naturally when the user
//! fixes the underlying data — the check re-runs against current state,
//! and a now-resolved warning no longer fires. [`auto_resolve`]
//! remains an internal helper for callers that need to clear obvious
//! cases (e.g. tests, future surfaces) once enough time has passed.
//!
//! A `-l` assertion is checked again whenever a write moves its field's
//! timeline before it, local or a sync's apply ([`detect_moved`],
//! da-iu8v1); a sync files only that kind, with `detected_by = sync_pull`.
//!
//! # Column meaning
//! - `id`: full 12-char base36 token.
//! - `hid`: 5-char prefix suitable for the CLI.
//! - `entry_slug`: the triggering (newer) entry's slug.
//! - `local_entry`: JSON of the triggering entry.
//! - `remote_entry`: JSON of the counterpart — the older conflicting local
//!   entry for `local_validator` rows; a received remote entry for
//!   `sync_pull`. `NULL` when no counterpart exists (orphan_end).
//! - `detected_at` / `resolved_at`: ISO 8601.
//! - `resolution`: NULL while pending; filled on resolve (auto or manual).
//! - `detected_by`: `local_validator` | `sync_pull`.
//! - `kind`: `double_open` | `orphan_end` | `overlap`
//!   | `same_state_repeat` | `last_state_mismatch`. Timeline problems only: an
//!   op refused by the sync chain is a sync notice (da-0c2ne).

use jiff::{SignedDuration, Timestamp};
use rusqlite::{params, Connection, OptionalExtension};

use crate::entry::{new_hid, Entry, Verb, SHORT_HID_LEN};
use crate::error::{DatumError, Result};
use crate::ids::Slug;
use crate::time::{now_timestamp, parse_utc, TimestampExt};

/// Source that filed a conflict row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectedBy {
    /// Post-write detection on a local insert (D5).
    LocalValidator,
    /// Sync-pull reconciliation (C4e).
    SyncPull,
}

impl DetectedBy {
    pub fn as_str(&self) -> &'static str {
        match self {
            DetectedBy::LocalValidator => "local_validator",
            DetectedBy::SyncPull => "sync_pull",
        }
    }
}

impl std::str::FromStr for DetectedBy {
    type Err = String;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "local_validator" => Ok(DetectedBy::LocalValidator),
            "sync_pull" => Ok(DetectedBy::SyncPull),
            other => Err(format!("unknown detected_by: '{other}'")),
        }
    }
}

/// Shape of the inconsistency a conflict row describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntegrityKind {
    /// A second `start` for a field that already has a live ongoing entry.
    /// Special case of [`Self::SameStateRepeat`] where the new state is `true`;
    /// retained as a distinct kind for the auto-resolver's close-older rule.
    DoubleOpen,
    /// A `stop`/`end` with no matching prior ongoing entry.
    OrphanEnd,
    /// Two `block`-shaped entries on the same field with overlapping
    /// `[start_time, end_time]` intervals.
    Overlap,
    /// A state-affecting entry whose effective state equals the field's
    /// computed active state immediately before the entry (S6). Generalizes
    /// double-start to arbitrary values — e.g. switching to the same string
    /// twice in a row.
    SameStateRepeat,
    /// An entry carried an explicit `--last-state=<v>` assertion whose
    /// normalized value differs from the state computed from history (S6).
    LastStateMismatch,
}

impl IntegrityKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            IntegrityKind::DoubleOpen => "double_open",
            IntegrityKind::OrphanEnd => "orphan_end",
            IntegrityKind::Overlap => "overlap",
            IntegrityKind::SameStateRepeat => "same_state_repeat",
            IntegrityKind::LastStateMismatch => "last_state_mismatch",
        }
    }
}

impl std::fmt::Display for IntegrityKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for IntegrityKind {
    type Err = String;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "double_open" => Ok(IntegrityKind::DoubleOpen),
            "orphan_end" => Ok(IntegrityKind::OrphanEnd),
            "overlap" => Ok(IntegrityKind::Overlap),
            "same_state_repeat" => Ok(IntegrityKind::SameStateRepeat),
            "last_state_mismatch" => Ok(IntegrityKind::LastStateMismatch),
            other => Err(format!("unknown kind: '{other}'")),
        }
    }
}

/// Resolution labels written to `integrity_warnings.resolution` when a row is
/// closed. These strings are user-visible through `datum conflicts list`
/// so keep them stable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    /// Auto-resolver closed the older `ongoing` entry at the newer's start.
    AutoCloseOlder,
    /// User asked to keep both entries; no auto-merge will run.
    KeepBoth,
    /// User asked to close the older entry (manual form of AutoCloseOlder).
    CloseOlder,
}

impl Resolution {
    pub fn as_str(&self) -> &'static str {
        match self {
            Resolution::AutoCloseOlder => "auto_close_older",
            Resolution::KeepBoth => "keep_both",
            Resolution::CloseOlder => "close_older",
        }
    }
}

impl std::fmt::Display for Resolution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One row from `integrity_warnings` rehydrated for callers.
#[derive(Debug, Clone)]
pub struct IntegrityWarning {
    pub id: String,
    pub hid: String,
    pub entry_slug: Slug,
    pub local_entry: Entry,
    pub remote_entry: Option<Entry>,
    pub detected_at: Timestamp,
    pub resolution: Option<String>,
    pub resolved_at: Option<Timestamp>,
    pub detected_by: DetectedBy,
    pub kind: IntegrityKind,
}

/// Detect overlap-style problems caused by `trigger`. Runs inside the
/// caller's transaction so detection rows land atomically with the insert
/// that produced the triggering entry. Returns the filed conflicts (if
/// any). A `None` return from a particular kind is normal — most inserts
/// don't create conflicts.
///
/// Callers should run this after the triggering entry has been inserted
/// (so queries that read the `entries` table see it).
pub fn detect_for_entry(
    conn: &Connection,
    trigger: &Entry,
    detected_by: DetectedBy,
) -> Result<Vec<IntegrityWarning>> {
    detect_for_entries(conn, std::slice::from_ref(trigger), detected_by)
}

/// Batched [`detect_for_entry`]: same rules, same results, but the
/// per-field history each rule consults is read **once for the whole
/// batch** instead of once per trigger (da-j8cu).
///
/// The per-trigger form asks two full-field questions — "what was the
/// state just before this row?" and "does this block overlap another?"
/// — and each one reads the field's entire history. Run in a loop over
/// N incoming rows that is O(N²): a sync pull of a real history stops
/// looking slow and starts looking hung. Here the field snapshots are
/// loaded lazily on first use and reused, so a batch costs one read per
/// touched field. Measured on one field of switches (release):
/// 2k triggers 11.5s → 8ms, 4k triggers 46.4s → 21ms.
///
/// The snapshots are taken when a field is first seen and are NOT
/// refreshed as the batch proceeds, so **every trigger must already be
/// in the `entries` table before the call** — the same post-insert
/// contract [`detect_for_entry`] has, applied to the whole slice. That
/// snapshot is also what makes the batch order-independent: an
/// out-of-order arrival sees the same history as its neighbours.
pub fn detect_for_entries(
    conn: &Connection,
    triggers: &[Entry],
    detected_by: DetectedBy,
) -> Result<Vec<IntegrityWarning>> {
    let mut snaps = FieldSnapshots::over(triggers);
    let mut filed = Vec::new();
    for trigger in triggers {
        detect_one(conn, trigger, detected_by, &mut snaps, &mut filed)?;
    }
    Ok(filed)
}

thread_local! {
    /// Each field's earliest instant the open transaction's writes changed
    /// its timeline at ([`moved`], da-iu8v1).
    static MOVED: std::cell::RefCell<std::collections::BTreeMap<String, Timestamp>> =
        Default::default();
}

/// Note a write of one entry, `pre` its row before and `post` after: its
/// field, from the earlier leading edge on, may hold a `-l` the write
/// contradicts. One that changes none of what the timeline reads (a
/// comment, a data key) moves nothing, and a dot asserting nothing — a
/// spec, an occur — is no row of the timeline (`OCCUR_DOT_SQL`).
pub(crate) fn moved(pre: Option<&Entry>, post: Option<&Entry>) {
    fn line(e: &Entry) -> impl PartialEq + '_ {
        (
            (&e.field, &e.at, &e.dur, &e.verb),
            (&e.state, &e.following_state, &e.user_asserted_last_state),
            (e.deleted_at.is_some(), &e.superseded_by),
        )
    }
    if pre.zip(post).is_some_and(|(a, b)| line(a) == line(b)) {
        return;
    }
    let dot = |e: &&Entry| {
        e.verb == Verb::Point
            && e.state
                .as_ref()
                .is_none_or(|s| *s == serde_json::Value::Bool(true))
            && e.user_asserted_last_state.is_none()
    };
    for e in pre.into_iter().chain(post).filter(|e| !dot(e)) {
        if let Some(at) = e.leading_edge_utc() {
            MOVED.with_borrow_mut(|m| {
                let from = m.entry(e.field.clone()).or_insert(at);
                *from = at.min(*from);
            });
        }
    }
}

/// Forget what [`moved`] noted: a transaction begins.
pub(crate) fn forget_moved() {
    MOVED.take();
}

/// Every `-l` assertion the writes [`moved`] noted may contradict, which it
/// forgets: the live rows of each field asserting a last state, from the
/// earliest instant the writes changed it at — a written entry's own, and
/// the later ones whose history they rewrote — on a local write as on a
/// sync's apply. Filed once an entry while one is pending, and not again
/// for a counterpart one was resolved against, so a warning the user
/// resolved stays so, a retime or all. Keyed by hid, which a retime keeps:
/// the slug moves.
pub(crate) fn detect_moved(conn: &Connection, detected_by: DetectedBy) -> Result<()> {
    let moved = MOVED.take();
    if moved.is_empty() {
        return Ok(());
    }
    let mut stmt = conn.prepare_cached(
        "SELECT * FROM entries
         WHERE field = ?1 AND at >= ?2
           AND deleted_at IS NULL AND superseded_by IS NULL
           AND user_asserted_last_state IS NOT NULL",
    )?;
    let mut triggers = Vec::new();
    for (field, from) in &moved {
        for e in stmt.query_map(
            params![field, from.to_rfc3339()],
            crate::db::row_to_entry_public,
        )? {
            let e = e?;
            if e.leading_edge_utc().is_some_and(|t| t >= *from) {
                triggers.push(e);
            }
        }
    }
    let mut filed = conn.prepare_cached(
        "SELECT 1 FROM integrity_warnings
         WHERE kind = 'last_state_mismatch' AND json_extract(local_entry, '$.hid') = ?1
           AND (resolution IS NULL OR json_extract(remote_entry, '$.hid') IS ?2)",
    )?;
    let mut snaps = FieldSnapshots::over(&triggers);
    for t in &triggers {
        let Some(counterpart) = detect_last_state_mismatch(conn, t, &mut snaps)? else {
            continue;
        };
        let against = counterpart.as_ref().map(|c| c.hid.as_str());
        if !filed.exists(params![t.hid.as_str(), against])? {
            file_warning(
                conn,
                t,
                counterpart.as_ref(),
                detected_by,
                IntegrityKind::LastStateMismatch,
            )?;
        }
    }
    Ok(())
}

/// Per-field history read once and reused across a batch of detections.
/// Both maps are lazily filled: a batch that carries no `Block` pays for
/// no block snapshot, and a field nobody triggers on is never read.
#[derive(Default)]
struct FieldSnapshots {
    /// Each field's state rows, read once — the oracle's input
    /// ([`crate::state::FieldStateRows`]).
    states: std::collections::HashMap<String, crate::state::FieldStateRows>,
    /// Live Block / BlockSwitch rows per field, in canonical oldest-first
    /// order, for the overlap scan.
    blocks: std::collections::HashMap<String, Vec<Entry>>,
    /// Each field's `[from, until]` the batch's state probes fall in.
    spans: std::collections::HashMap<String, (Timestamp, Timestamp)>,
}

impl FieldSnapshots {
    /// Snapshots for `triggers`. Every state probe sits just before a
    /// trigger's leading edge or at its `occur`, so a field's state rows
    /// are read over its triggers' span and no further (da-asgt4).
    fn over(triggers: &[Entry]) -> Self {
        let mut snaps = FieldSnapshots::default();
        for t in triggers {
            let Some(span) = t
                .leading_edge_utc()
                .zip(t.at.as_ref().map(|o| o.timestamp()))
            else {
                continue;
            };
            let lo = span.0.plus(-SignedDuration::from_micros(1));
            snaps
                .spans
                .entry(t.field.clone())
                .and_modify(|(l, h)| (*l, *h) = ((*l).min(lo), (*h).max(span.1)))
                .or_insert((lo, span.1));
        }
        snaps
    }

    /// State of `field` at `probe`, as though `exclude_hid` had never
    /// been written.
    fn state_at(
        &mut self,
        conn: &Connection,
        field: &str,
        probe: Timestamp,
        exclude_hid: &str,
    ) -> Result<Option<serde_json::Value>> {
        if !self.states.contains_key(field) {
            // Transitions only: a TRACK document declares a field, it does
            // not open or close it (da-c8mh).
            let rows = match self.spans.get(field) {
                Some(&(from, until)) => crate::state::FieldStateRows::load_transitions_between(
                    conn, field, from, until,
                )?,
                None => crate::state::FieldStateRows::default(),
            };
            self.states.insert(field.to_string(), rows);
        }
        Ok(self.states[field].at(probe, Some(exclude_hid)))
    }

    fn blocks(&mut self, conn: &Connection, field: &str) -> Result<&[Entry]> {
        if !self.blocks.contains_key(field) {
            self.blocks
                .insert(field.to_string(), load_blocks_for_field(conn, field)?);
        }
        Ok(&self.blocks[field])
    }
}

fn detect_one(
    conn: &Connection,
    trigger: &Entry,
    detected_by: DetectedBy,
    snaps: &mut FieldSnapshots,
    filed: &mut Vec<IntegrityWarning>,
) -> Result<()> {
    // da-nm5b: detection under v3 verbs.
    // - Switch with state=Bool(true) on a field whose pre-trigger state is
    //   also Bool(true) → DoubleOpen.
    // - Switch with state=Bool(false) on a field with no prior history
    //   → OrphanEnd (no counterpart).
    // - Switch where (normalized) state shares an element with the prior
    //   state but is not the open/open case → SameStateRepeat.
    // - Block / BlockSwitch whose [occur, occur+dur] interval overlaps an
    //   existing Block/BlockSwitch on the same field → Overlap.
    // - LastStateMismatch (S6) is independent of the above.

    // da-c8mh: a TRACK document is a DECLARATION, not a transition. One
    // written before da-6fvys carries `false` on a switch or span field,
    // which is exactly the shape OrphanEnd is looking for, so detection
    // skips it entirely.
    if crate::track::track_verb(trigger).is_some() {
        return Ok(());
    }

    // Deliberately a local verb match, not a shape.rs predicate: detection
    // rules key on per-verb-family STORAGE semantics, and a new verb should
    // conservatively get no detection until a rule is written for it.
    if matches!(trigger.verb, Verb::Switch) {
        let new_norm = trigger
            .state
            .as_ref()
            .map(|v| crate::state::normalize_state(v).to_json())
            .unwrap_or(serde_json::Value::Null);

        let prior_at_probe = if let Some(ts) = trigger.at.as_ref() {
            let probe = ts.timestamp().plus(-SignedDuration::from_micros(1));
            snaps.state_at(conn, &trigger.field, probe, trigger.hid.as_str())?
        } else {
            None
        };

        // OrphanEnd: a state=false transition arriving at a field that has
        // never been opened. The probe reads TRANSITIONS only, so the TRACK
        // document that brought the field into being — which sits in
        // `false` itself — is not mistaken for an open (da-c8mh).
        if is_close_state(&new_norm) && prior_at_probe.is_none() {
            filed.push(file_warning(
                conn,
                trigger,
                None,
                detected_by,
                IntegrityKind::OrphanEnd,
            )?);
        } else if let Some(prior) = prior_at_probe.as_ref() {
            // da-acft: only DoubleOpen (both states normalized to
            // `true`) is stored at insert. Other state-share patterns
            // — same string, partial parallel overlap — are surfaced
            // live by [`list_repeated_states`] so the warning clears
            // automatically once the user fixes the underlying data.
            if is_open_state(&new_norm)
                && is_open_state(prior)
                && states_share_element(&new_norm, prior)
            {
                if let Some(hit) = find_recent_state_setter(conn, trigger)? {
                    filed.push(file_warning(
                        conn,
                        trigger,
                        Some(&hit),
                        detected_by,
                        IntegrityKind::DoubleOpen,
                    )?);
                }
            }
        }
    }

    // Local on purpose: overlap is a dur-interval storage concern, not a
    // render decision — coupling it to shape.rs predicates would invert
    // the dependency direction.
    if matches!(trigger.verb, Verb::Block | Verb::BlockSwitch) {
        let overlap = find_overlapping_block(snaps.blocks(conn, &trigger.field)?, trigger).cloned();
        if let Some(other) = overlap {
            filed.push(file_warning(
                conn,
                trigger,
                Some(&other),
                detected_by,
                IntegrityKind::Overlap,
            )?);
        }
    }

    if let Some(mismatch) = detect_last_state_mismatch(conn, trigger, snaps)? {
        filed.push(file_warning(
            conn,
            trigger,
            mismatch.as_ref(),
            detected_by,
            IntegrityKind::LastStateMismatch,
        )?);
    }

    Ok(())
}

/// da-acft: every live state-bearing row whose normalized state *equals*
/// the state its field was in just before it — the same question the
/// render's `!` asks ([`crate::state::FieldStateRows::at`] at the row's
/// leading edge minus a microsecond, the row itself left out), over the
/// same rows (TRANSITIONS: a TRACK declaration is not one, da-c8mh), so
/// the warning and the mark cannot disagree (da-u5l1o). A block that has
/// ended hands its field back, so a switch after it is compared with
/// the state that resumed, not with the block. Excludes the open/open
/// case — that's [`IntegrityKind::DoubleOpen`], still filed at insert
/// because the auto-resolver acts on it.
///
/// This is a live computation: nothing is stored, and a user who
/// fixes the underlying data (backfill missing transition, delete
/// duplicate) stops seeing the row on the next call. The previous
/// model — a stored row written by [`detect_for_entry`] — left stale
/// warnings sitting in `integrity_warnings` long after the data was
/// repaired, because there was no auto-resolution rule for the kind.
///
/// A repeat is a state *equal* to the one before it
/// ([`states_equal_set_aware`]), with `Parallel` values compared as
/// order-insensitive multisets. da-g1b8: this used to test set
/// intersection (`states_share_element`), so `"vertical"` →
/// `["vertical","sit"]` — adding a concurrent element, an ordinary
/// transition — reported as a repeat. Intersection stays where it
/// belongs, on [`IntegrityKind::DoubleOpen`].
pub fn list_repeated_states(conn: &Connection) -> Result<Vec<Entry>> {
    Ok(list_repeats(conn, None)?
        .into_iter()
        .map(|r| r.entry)
        .collect())
}

/// One row [`list_repeated_states`] names, with what tells its two kinds
/// apart (da-vwymi): a repeated CLOSE is usually a duplicate and changes
/// nothing, while a repeated OPEN usually means a close or switch is missing
/// before it, and `stats` counts the whole span it sits in as that state.
pub struct Repeat {
    pub entry: Entry,
    /// For a repeated open — any state but closed — the span it sits in:
    /// from when the field entered the state it repeats to when it next
    /// left it, `None` while it is still in it. `None` for a repeated close.
    pub span: Option<(Timestamp, Option<Timestamp>)>,
}

/// [`list_repeated_states`] with each row's [`Repeat::span`], of every
/// field or of `fields` alone: a field's repeats are read from its own rows.
pub fn list_repeats(conn: &Connection, fields: Option<&[String]>) -> Result<Vec<Repeat>> {
    let sql = format!(
        "SELECT * FROM entries
         WHERE {participation}
           AND {transitions}
           AND {of}
         ORDER BY field, {order}",
        participation = crate::db::STATE_PARTICIPATION_SQL,
        transitions = crate::track::NOT_A_DECLARATION_SQL,
        of = match fields {
            Some(_) => "field IN (SELECT value FROM json_each(?1))",
            None => "?1 IS NULL",
        },
        order = crate::db::STATE_ORDER_OLDEST_FIRST,
    );
    let mut stmt = conn.prepare(&sql)?;
    let fields = fields.map(serde_json::to_string).transpose()?;
    let entries = stmt
        .query_map(params![fields], crate::db::row_to_entry_public)?
        .collect::<rusqlite::Result<Vec<Entry>>>()
        .map_err(DatumError::Db)?;
    let mut hits = Vec::new();
    for field in entries.chunk_by(|a, b| a.field == b.field) {
        let rows = crate::state::FieldStateRows::from_entries(field);
        let changes = std::cell::OnceCell::new();
        hits.extend(field_repeats(&rows, field, || {
            changes.get_or_init(|| rows.changes()).as_slice()
        }));
    }
    // Across fields, in the canonical oldest-first order.
    hits.sort_by_cached_key(|r| {
        let e = &r.entry;
        (e.at.as_ref().map(|t| t.timestamp()), e.slug.to_string())
    });
    Ok(hits)
}

/// [`list_repeats`] of every field from rows already read, every row of the
/// table (`datum check`'s walk, da-rryi4): those the SQL reads, the live
/// timed rows that declare nothing, taken here, so none is decoded twice.
pub fn repeats_among(entries: &[Entry]) -> Vec<Repeat> {
    let mut read: Vec<&Entry> = (entries.iter())
        .filter(|e| e.at.is_some() && e.deleted_at.is_none() && e.superseded_by.is_none())
        .filter(|e| {
            let track = e.extra_metadata.as_ref().and_then(|m| m.get("track"));
            track.is_none_or(serde_json::Value::is_null)
        })
        .collect();
    read.sort_by_cached_key(|e| {
        (
            e.field.clone(),
            e.at.as_ref().map(|t| t.timestamp()),
            e.slug.to_string(),
        )
    });
    let mut hits = Vec::new();
    for field in read.chunk_by(|a, b| a.field == b.field) {
        let rows = crate::state::FieldStateRows::from_entries(field.iter().copied());
        let changes = std::cell::OnceCell::new();
        hits.extend(field_repeats(&rows, field.iter().copied(), || {
            changes.get_or_init(|| rows.changes()).as_slice()
        }));
    }
    hits.sort_by_cached_key(|r| {
        let e = &r.entry;
        (e.at.as_ref().map(|t| t.timestamp()), e.slug.to_string())
    });
    hits
}

/// The [`Repeat`]s among `entries`, one field's oldest first, `rows` being
/// that field's and `changes` its [`crate::state::FieldStateRows::changes`]
/// over at least every span one of them sits in, asked for only once a
/// repeat needs its span.
fn field_repeats<'a, 'e>(
    rows: &crate::state::FieldStateRows,
    entries: impl IntoIterator<Item = &'e Entry>,
    changes: impl Fn() -> &'a [crate::state::StateChange<'a>],
) -> Vec<Repeat> {
    let mut hits = Vec::new();
    for entry in entries {
        let Some(new_norm) = repeated(rows, entry) else {
            continue;
        };
        let span = (!is_close_state(&new_norm)).then(|| {
            let edge = entry
                .leading_edge_utc()
                .expect("a repeat has a leading edge");
            let probe = edge.plus(-SignedDuration::from_micros(1));
            let changes = changes();
            let same = |c: &&crate::state::StateChange| same_state(&c.state, &new_norm);
            let (before, after) = changes.split_at(changes.partition_point(|c| c.at <= probe));
            let start = before.iter().rev().take_while(same).last();
            let end = after.iter().find(|c| !same(c));
            (start.map_or(edge, |c| c.at), end.map(|c| c.at))
        });
        hits.push(Repeat {
            entry: entry.clone(),
            span,
        });
    }
    hits
}

/// Whether a change's `state` is `norm`, a state already normalized, as a
/// repeat's span reads it.
fn same_state(state: &serde_json::Value, norm: &serde_json::Value) -> bool {
    states_equal_set_aware(&crate::state::normalize_state(state).to_json(), norm)
}

/// [`list_repeats`] of `field` from the stretch the state in force just
/// before `edge` began (da-rryi4): what `datum check` reads again where the
/// field changed at or after `edge` and nowhere before it. A repeat before
/// that stretch, and its span, which ends where the stretch begins, are as
/// they were; each one in it is found again with its whole span. The
/// field's rows are read from a window stepping back from `edge` until a
/// change into that state is in it, so a run of one state reaches back
/// as far as it goes, at most to the field's first row; with no state in
/// force where the window begins, none reaches across it. Returns where the
/// stretch begins, and its repeats.
pub fn repeats_from(
    conn: &Connection,
    field: &str,
    edge: Timestamp,
) -> Result<(Timestamp, Vec<Repeat>)> {
    use crate::state::FieldStateRows;
    let far = Timestamp::MAX;
    let probe = edge.plus(-SignedDuration::from_micros(1));
    // A field of moments alone has no repeat ([`repeated`]) anywhere.
    let other: Option<i64> = conn
        .query_row(
            &format!(
                "SELECT 1 FROM entries WHERE field = ?1 AND {} AND dur IS NOT 'MOMENT' LIMIT 1",
                crate::db::STATE_PARTICIPATION_SQL
            ),
            params![field],
            |r| r.get(0),
        )
        .optional()?;
    if other.is_none() {
        return Ok((Timestamp::MIN, Vec::new()));
    }
    let first: Option<String> = conn.query_row(
        &format!(
            "SELECT min(at) FROM entries WHERE field = ?1 AND {}",
            crate::db::STATE_PARTICIPATION_SQL
        ),
        params![field],
        |r| r.get(0),
    )?;
    // Before its first row, nothing is in force: the last window.
    let first = first.and_then(|f| parse_utc(&f).ok());
    let first = first
        .map_or(edge, |f| f.min(edge))
        .plus(-SignedDuration::from_secs(1));
    // Each step reads four times as far back, and `from` stops at `first`,
    // where the loop ends whatever it finds: a few steps at most.
    let mut back = BLOCK_REACH;
    loop {
        let from = edge.plus(-back).max(first);
        let rows = FieldStateRows::load_transitions_between(conn, field, from, far)?;
        // The first, where a row decides one, is the state in force at
        // `from`, which need not have begun there: the stretch is found only
        // past it. Where none does, nothing reaches across `from`.
        let changes = rows.changes_between(from, far);
        let in_force = changes.first().is_some_and(|c| c.at == from);
        let before = changes.partition_point(|c| c.at <= probe);
        let begins = match changes[..before].last() {
            None => Some(from),
            Some(last) => {
                let norm = crate::state::normalize_state(&last.state).to_json();
                let run = changes[..before]
                    .iter()
                    .rev()
                    .take_while(|c| same_state(&c.state, &norm))
                    .count();
                (run < before || !in_force).then(|| changes[before - run].at)
            }
        };
        let Some(begins) = begins else {
            // A block running from before the field's first `at`: the
            // whole field, which no stretch begins before.
            if from == first {
                let field = [field.to_string()];
                return Ok((Timestamp::MIN, list_repeats(conn, Some(&field))?));
            }
            back *= 4;
            continue;
        };
        // A moment is never a repeat ([`repeated`]): its row is not read.
        let sql = format!(
            "SELECT * FROM entries
             WHERE field = ?1 AND {participation} AND {transitions} AND at >= ?2
               AND dur IS NOT 'MOMENT'
             ORDER BY {order}",
            participation = crate::db::STATE_PARTICIPATION_SQL,
            transitions = crate::track::NOT_A_DECLARATION_SQL,
            order = crate::db::STATE_ORDER_OLDEST_FIRST,
        );
        let entries: Vec<Entry> = conn
            .prepare(&sql)?
            .query_map(
                params![field, begins.to_rfc3339()],
                crate::db::row_to_entry_public,
            )?
            .collect::<rusqlite::Result<Vec<Entry>>>()
            .map_err(DatumError::Db)?
            .into_iter()
            .filter(|e| e.leading_edge_utc().is_some_and(|t| t >= begins))
            .collect();
        let hits = field_repeats(&rows, &entries, || changes.as_slice());
        return Ok((begins, hits));
    }
}

/// The state `entry` repeats, normalized, or `None` when it is no repeat:
/// the state its field was in just before it, `rows` being the field's.
fn repeated(rows: &crate::state::FieldStateRows, entry: &Entry) -> Option<serde_json::Value> {
    let (new_state, edge) = (entry.state.as_ref()?, entry.leading_edge_utc()?);
    // A moment of the state in force carries data, not a repeat:
    // «ran 10k» at the end of a run (vividn, 2026-10-12, da-0sjt8).
    if entry.dur.as_ref().is_some_and(|d| d.is_instant()) {
        return None;
    }
    let probe = edge.plus(-SignedDuration::from_micros(1));
    let prior = rows.at(probe, Some(entry.hid.as_str()))?;
    let new_norm = crate::state::normalize_state(new_state).to_json();
    let prior_norm = crate::state::normalize_state(&prior).to_json();
    let both_open = is_open_state(&new_norm) && is_open_state(&prior_norm);
    (states_equal_set_aware(&new_norm, &prior_norm) && !both_open).then_some(new_norm)
}

/// How far past a window [`findings_between`] reads for a block that
/// begins in it: a block's `at` is its END, its leading edge
/// `at - dur`. The dayview's own buffer, so a block longer than it
/// is not found from a window holding only its start.
pub const BLOCK_REACH: SignedDuration = SignedDuration::from_hours(48);

/// [`list_repeats`] of the entries whose leading edge is in `[from,
/// until)`, at the cost of the window rather than the history: each
/// field's rows are [`crate::state::FieldStateRows::load_transitions_between`],
/// which answers there as the whole history does. The SQL reads
/// `at`, the filter the leading edge, which is `at` for
/// every shape but a block, and up to [`BLOCK_REACH`] before it for one.
/// A span says only whether the repeat opens, not how long.
fn repeats_between(conn: &Connection, from: Timestamp, until: Timestamp) -> Result<Vec<Repeat>> {
    let sql = format!(
        "SELECT * FROM entries
         WHERE {participation}
           AND {transitions}
           AND at >= ?1 AND at <= ?2
         ORDER BY field, {order}",
        participation = crate::db::STATE_PARTICIPATION_SQL,
        transitions = crate::track::NOT_A_DECLARATION_SQL,
        order = crate::db::STATE_ORDER_OLDEST_FIRST,
    );
    let mut stmt = conn.prepare(&sql)?;
    let reach = until.plus(BLOCK_REACH);
    let entries = stmt
        .query_map(
            params![from.to_rfc3339(), reach.to_rfc3339()],
            crate::db::row_to_entry_public,
        )?
        .collect::<rusqlite::Result<Vec<Entry>>>()
        .map_err(DatumError::Db)?;
    let mut hits = Vec::new();
    for field in entries.chunk_by(|a, b| a.field == b.field) {
        let rows = crate::state::FieldStateRows::load_transitions_between(
            conn,
            &field[0].field,
            from.plus(-SignedDuration::from_secs(1)),
            reach,
        )?;
        for entry in field {
            let edge = entry.leading_edge_utc();
            if !edge.is_some_and(|t| (from..until).contains(&t)) {
                continue;
            }
            if let Some(state) = repeated(&rows, entry) {
                hits.push(Repeat {
                    entry: entry.clone(),
                    // A placeholder: `findings` reads only whether it is
                    // there, and `from` is the window's, not the repeat's.
                    span: (!is_close_state(&state)).then_some((from, None)),
                });
            }
        }
    }
    Ok(hits)
}

/// What `datum check integrity` reports, and so what the dayview marks
/// (da-0lful): the pending stored warnings but a same_state_repeat, which
/// is computed live since da-acft, and those live [`Repeat`]s.
pub struct Pending {
    /// A row that does not decode is its id and why, for `check` to name.
    pub stored: Vec<std::result::Result<IntegrityWarning, (String, rusqlite::Error)>>,
    pub repeats: Vec<Repeat>,
}

/// One of [`Pending`]'s rows where it happened: its entry's own instant
/// (the leading edge, where a repeat is found), its field, and what is
/// wrong in check's words.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub at: Timestamp,
    pub field: String,
    pub what: &'static str,
}

/// [`Pending`], read: its repeats of every field, or of `fields` alone.
pub fn pending(conn: &Connection, fields: Option<&[String]>) -> Result<Pending> {
    Ok(Pending {
        stored: pending_stored(conn)?,
        repeats: list_repeats(conn, fields)?,
    })
}

/// [`Pending::findings`] in `[from, until)`, read at the cost of the
/// window: the dayview asks it of every picture.
pub fn findings_between(
    conn: &Connection,
    from: Timestamp,
    until: Timestamp,
) -> Result<Vec<Finding>> {
    let found = Pending {
        stored: pending_stored(conn)?,
        repeats: repeats_between(conn, from, until)?,
    };
    let mut findings = found.findings();
    findings.retain(|f| (from..until).contains(&f.at));
    Ok(findings)
}

fn pending_stored(
    conn: &Connection,
) -> Result<Vec<std::result::Result<IntegrityWarning, (String, rusqlite::Error)>>> {
    let filter = ListFilter {
        kind: None,
        pending: Some(true),
    };
    let mut stored = list_rows(conn, &filter)?;
    stored.retain(|r| !matches!(r, Ok(w) if w.kind == IntegrityKind::SameStateRepeat));
    // da_i7rc3i1k, da_awwi17n3: each stored kind is judged again against
    // the field as it is now, so the backfill, delete or retime that makes
    // it false clears it, as a backfill clears a repeated_state.
    let filed: Vec<(IntegrityKind, Entry)> = (stored.iter().flatten())
        .filter_map(|w| {
            let e = current_entry(conn, w.local_entry.hid.as_str()).transpose()?;
            Some(e.map(|e| (w.kind, e)))
        })
        .collect::<Result<_>>()?;
    let entries: Vec<Entry> = filed.iter().map(|(_, e)| e.clone()).collect();
    let mut snaps = FieldSnapshots::over(&entries);
    let mut gone = std::collections::HashSet::new();
    for (kind, e) in &filed {
        if !still_holds(conn, *kind, e, &mut snaps)? {
            gone.insert((*kind, e.hid.to_string()));
        }
    }
    stored
        .retain(|r| !matches!(r, Ok(w) if gone.contains(&(w.kind, w.local_entry.hid.to_string()))));
    Ok(stored)
}

/// Whether the finding `kind` filed on `e` is still true of the field now:
/// [`detect_one`]'s test for it, its counterpart not looked up again.
fn still_holds(
    conn: &Connection,
    kind: IntegrityKind,
    e: &Entry,
    snaps: &mut FieldSnapshots,
) -> Result<bool> {
    Ok(match kind {
        IntegrityKind::DoubleOpen => opened_while_open(conn, e, snaps)?,
        IntegrityKind::OrphanEnd => {
            let Some(at) = e.at.as_ref() else {
                return Ok(true);
            };
            let probe = at.timestamp().plus(-SignedDuration::from_micros(1));
            (snaps.state_at(conn, &e.field, probe, e.hid.as_str())?).is_none()
        }
        IntegrityKind::Overlap => {
            find_overlapping_block(snaps.blocks(conn, &e.field)?, e).is_some()
        }
        IntegrityKind::LastStateMismatch => last_state_found(conn, e, snaps)?.is_some(),
        IntegrityKind::SameStateRepeat => false,
    })
}

/// The live row `hid` names, if any.
fn current_entry(conn: &Connection, hid: &str) -> Result<Option<Entry>> {
    conn.query_row(
        "SELECT * FROM entries WHERE hid = ?1 AND deleted_at IS NULL AND superseded_by IS NULL",
        params![hid],
        crate::db::row_to_entry_public,
    )
    .optional()
    .map_err(DatumError::Db)
}

/// Whether `e` opens its field while it is already open, in time order:
/// [`detect_one`]'s state test. Its counterpart lookup is not asked again,
/// since a field open just before `e` has a row that opened it.
fn opened_while_open(conn: &Connection, e: &Entry, snaps: &mut FieldSnapshots) -> Result<bool> {
    let Some(at) = e.at.as_ref() else {
        return Ok(true);
    };
    let state = (e.state.as_ref())
        .map(|v| crate::state::normalize_state(v).to_json())
        .unwrap_or(serde_json::Value::Null);
    let probe = at.timestamp().plus(-SignedDuration::from_micros(1));
    let prior = snaps.state_at(conn, &e.field, probe, e.hid.as_str())?;
    Ok(prior.is_some_and(|p| {
        is_open_state(&state) && is_open_state(&p) && states_share_element(&state, &p)
    }))
}

impl Pending {
    /// Each row's [`Finding`]. A timeless entry is at no instant, and has
    /// none.
    pub fn findings(&self) -> Vec<Finding> {
        let stored = (self.stored.iter().flatten()).filter_map(|w| {
            let what = match w.kind {
                IntegrityKind::DoubleOpen => "opened while already open",
                IntegrityKind::OrphanEnd => "closed with nothing open",
                IntegrityKind::Overlap => "overlaps another block on its field",
                IntegrityKind::LastStateMismatch => "its --last-state disagrees with history",
                // [`pending`] keeps no stored repeat.
                IntegrityKind::SameStateRepeat => return None,
            };
            Some((&w.local_entry, what))
        });
        let repeats = self.repeats.iter().map(|r| match r.span {
            Some(_) => (&r.entry, "switched into the state it was already in"),
            None => (&r.entry, "closed while already closed"),
        });
        (stored.chain(repeats))
            .filter_map(|(e, what)| {
                Some(Finding {
                    at: e.leading_edge_utc()?,
                    field: e.field.clone(),
                    what,
                })
            })
            .collect()
    }
}

/// State value indicating "field is open" — the canonical shorthand
/// produced by `datum start` after [`crate::verb::derive_verb`] runs.
fn is_open_state(v: &serde_json::Value) -> bool {
    matches!(v, serde_json::Value::Bool(true))
}

/// State value indicating "field is closed" — the canonical shorthand
/// produced by `datum stop`.
fn is_close_state(v: &serde_json::Value) -> bool {
    matches!(v, serde_json::Value::Bool(false))
}

/// Look up the most recent state-setting entry strictly before the
/// trigger's `at`. Used as the `remote_entry` snapshot on
/// DoubleOpen / SameStateRepeat conflicts so the resolver UI can show
/// "this conflicts with that one over there".
fn find_recent_state_setter(conn: &Connection, trigger: &Entry) -> Result<Option<Entry>> {
    let Some(ts) = &trigger.at else {
        return Ok(None);
    };
    let at_str = ts.utc().to_rfc3339();
    // Verb list is a SHAPE filter (state-setting entry kinds), not the
    // state-participation rule; the ordering is the canonical one (da-ylet).
    let sql = format!(
        "SELECT * FROM entries
         WHERE field = ?1
           AND deleted_at IS NULL AND superseded_by IS NULL
           AND verb IN ('switch', 'block-switch', 'point-switch')
           AND at IS NOT NULL
           AND at < ?2
           AND hid != ?3
         ORDER BY {order}
         LIMIT 1",
        order = crate::db::STATE_ORDER_NEWEST_FIRST,
    );
    conn.query_row(
        &sql,
        params![trigger.field, at_str, trigger.hid.as_str()],
        crate::db::row_to_entry_public,
    )
    .optional()
    .map_err(DatumError::Db)
}

/// Every live Block / BlockSwitch on `field` that carries an interval, in
/// canonical oldest-first order. Read once per field per batch and scanned
/// in memory by [`find_overlapping_block`]; the trigger's own row is
/// filtered there (by hid) rather than here, so one snapshot serves every
/// trigger on the field.
fn load_blocks_for_field(conn: &Connection, field: &str) -> Result<Vec<Entry>> {
    let sql = format!(
        "SELECT * FROM entries
         WHERE field = ?1
           AND deleted_at IS NULL AND superseded_by IS NULL
           AND verb IN ('block', 'block-switch')
           AND at IS NOT NULL
           AND dur IS NOT NULL
         ORDER BY {order}",
        order = crate::db::STATE_ORDER_OLDEST_FIRST,
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![field], crate::db::row_to_entry_public)?;
    rows.map(|r| r.map_err(DatumError::Db)).collect()
}

/// Find a live Block / BlockSwitch on the same field whose
/// `[occur-dur, occur]` interval overlaps the trigger's — `at`
/// is a block's END and the duration precedes it (da-zwct). Touching
/// boundaries (one ends exactly when the other starts) do NOT overlap —
/// a back-to-back schedule is legitimate. Returns the first hit; the
/// caller files exactly one Overlap row per trigger.
fn find_overlapping_block<'a>(blocks: &'a [Entry], trigger: &Entry) -> Option<&'a Entry> {
    let trig_end = trigger.at.as_ref()?.timestamp();
    let trig_start = trigger.computed_start_utc()?;

    blocks.iter().find(|other| {
        if other.hid == trigger.hid {
            return false;
        }
        let (Some(o_at), Some(o_start)) = (other.at.as_ref(), other.computed_start_utc()) else {
            return false;
        };
        trig_start < o_at.timestamp() && o_start < trig_end
    })
}

// The set-aware state comparisons live in `state` (pure, no SQLite) and are
// re-exported here for the callers that always knew them by this path.
pub use crate::state::{states_equal_set_aware, states_share_element};

/// S6/S12: compare the user's explicit `-l` assertion against the computed
/// last-state. `Ok(None)` when there's no assertion or the assertion
/// matches; `Ok(Some(_))` on mismatch — the inner Option is a counterpart
/// entry for display (may be None if no prior entry exists).
fn detect_last_state_mismatch(
    conn: &Connection,
    trigger: &Entry,
    snaps: &mut FieldSnapshots,
) -> Result<Option<Option<Entry>>> {
    let Some((probe, _)) = last_state_found(conn, trigger, snaps)? else {
        return Ok(None);
    };
    let at_str = probe.to_rfc3339();
    let sql = format!(
        "SELECT * FROM entries
         WHERE field = ?1
           AND deleted_at IS NULL AND superseded_by IS NULL
           AND verb IN ('switch', 'block', 'block-switch', 'point-switch')
           AND at IS NOT NULL
           AND at <= ?2
           AND hid != ?3
         ORDER BY {order}
         LIMIT 1",
        order = crate::db::STATE_ORDER_NEWEST_FIRST,
    );
    let counterpart = conn
        .query_row(
            &sql,
            params![trigger.field, at_str, trigger.hid.as_str()],
            crate::db::row_to_entry_public,
        )
        .optional()
        .map_err(DatumError::Db)?;
    Ok(Some(counterpart))
}

/// The probe and the state `trigger`'s field holds there when it is not
/// the one `-l` / `-L` asserted; `None` when it is, or nothing is asserted.
fn last_state_found(
    conn: &Connection,
    trigger: &Entry,
    snaps: &mut FieldSnapshots,
) -> Result<Option<(Timestamp, serde_json::Value)>> {
    let Some(asserted_raw) = trigger.user_asserted_last_state.as_ref() else {
        return Ok(None);
    };
    // da-zwct: `-l` asserts the state the row walked in on, so the probe
    // sits just before the row's LEADING edge — a duration before
    // `at` for a block, whose stored instant is its end.
    let Some(probe) = trigger
        .leading_edge_utc()
        .map(|t| t.plus(-SignedDuration::from_micros(1)))
    else {
        return Ok(None);
    };
    let actual = snaps
        .state_at(conn, &trigger.field, probe, trigger.hid.as_str())?
        .unwrap_or(serde_json::Value::Null);
    // da-jy76y: an on/off field's states are `true` and `false`, which a
    // person types and reads as `on` and `off`.
    let asserted = match (asserted_raw, &actual) {
        (serde_json::Value::String(s), serde_json::Value::Bool(_)) if s == "on" || s == "off" => {
            serde_json::Value::Bool(s == "on")
        }
        _ => crate::state::normalize_state(asserted_raw).to_json(),
    };
    Ok((!states_equal_set_aware(&asserted, &actual)).then_some((probe, actual)))
}

/// `-L` (da-ovnf9): refuse `entry` unless its field holds the state it
/// asserts from just before it on — that state, and no change of the field
/// logged since — read on `conn`'s open
/// transaction, the one that writes it, so no other writer moves the field
/// between the check and the write. The "since" is what makes a claim made
/// NOW one: two racing claims each read their time before the lock, and
/// the later one may land first.
pub fn ensure_last_state(conn: &Connection, entry: &Entry) -> Result<()> {
    let claimed = entry.user_asserted_last_state.as_ref().map(state_name);
    let claimed = claimed.unwrap_or_default();
    let snaps = &mut FieldSnapshots::over(std::slice::from_ref(entry));
    if let Some((_, found)) = last_state_found(conn, entry, snaps)? {
        return Err(DatumError::Other(format!(
            "-L {claimed}: {} is in {}, so nothing is written",
            entry.field,
            state_name(&found)
        )));
    }
    // From the probe on, where the state read above stops: a row between
    // the probe and the edge, a microsecond later, is a change too.
    let Some(probe) = entry
        .leading_edge_utc()
        .map(|t| t.plus(-SignedDuration::from_micros(1)))
    else {
        return Ok(());
    };
    let sql = format!(
        "SELECT state FROM entries
          WHERE field = ?1 AND {participation} AND {declaration}
            AND NOT {dot} AND at >= ?2 AND hid != ?3
          ORDER BY {order} LIMIT 1",
        participation = crate::db::STATE_PARTICIPATION_SQL,
        declaration = crate::track::NOT_A_DECLARATION_SQL,
        dot = crate::state::OCCUR_DOT_SQL,
        order = crate::db::STATE_ORDER_NEWEST_FIRST,
    );
    let later: Option<Option<String>> = conn
        .query_row(
            &sql,
            params![entry.field, probe.to_rfc3339(), entry.hid.as_str()],
            |r| r.get(0),
        )
        .optional()?;
    match later {
        None => Ok(()),
        Some(state) => {
            let state = state.and_then(|s| serde_json::from_str(&s).ok());
            Err(DatumError::Other(format!(
                "-L {claimed}: {} has changed since, to {}, so nothing is written",
                entry.field,
                state_name(&state.unwrap_or(serde_json::Value::Null))
            )))
        }
    }
}

/// A state as a refusal names it: a string bare, an on/off field's as
/// `on` and `off`, none as `no state`.
pub fn state_name(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Bool(true) => "on".into(),
        serde_json::Value::Bool(false) => "off".into(),
        serde_json::Value::Null => "no state".into(),
        v => v.to_string(),
    }
}

/// The state `entry`'s field holds just before it, where `-l` reads it:
/// the set `+=`, `-=` and `_0` change (da-9eh7d). `None` for a timeless
/// entry, which has no before.
pub fn state_before(conn: &Connection, entry: &Entry) -> Result<Option<serde_json::Value>> {
    let Some(probe) = entry
        .leading_edge_utc()
        .map(|t| t.plus(-SignedDuration::from_micros(1)))
    else {
        return Ok(None);
    };
    let state = FieldSnapshots::over(std::slice::from_ref(entry)).state_at(
        conn,
        &entry.field,
        probe,
        entry.hid.as_str(),
    )?;
    Ok(Some(state.unwrap_or(serde_json::Value::Null)))
}

fn file_warning(
    conn: &Connection,
    trigger: &Entry,
    counterpart: Option<&Entry>,
    detected_by: DetectedBy,
    kind: IntegrityKind,
) -> Result<IntegrityWarning> {
    let id: String = new_hid().into_string();
    let hid: String = id.chars().take(SHORT_HID_LEN).collect();
    let local_json = serde_json::to_string(trigger)?;
    let remote_json = match counterpart {
        Some(e) => Some(serde_json::to_string(e)?),
        None => None,
    };
    let now = now_timestamp();
    let now_str = now.to_rfc3339();
    conn.execute(
        r#"INSERT INTO integrity_warnings (
            id, hid, entry_slug, local_entry, remote_entry,
            detected_at, resolution, resolved_at, detected_by, kind
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, NULL, ?7, ?8)"#,
        params![
            id,
            hid,
            trigger.slug,
            local_json,
            remote_json,
            now_str,
            detected_by.as_str(),
            kind.as_str(),
        ],
    )?;
    Ok(IntegrityWarning {
        id,
        hid,
        entry_slug: trigger.slug.clone(),
        local_entry: trigger.clone(),
        remote_entry: counterpart.cloned(),
        detected_at: now,
        resolution: None,
        resolved_at: None,
        detected_by,
        kind,
    })
}

/// Filter for [`list`]. `None` matches any row of that axis.
#[derive(Debug, Clone, Default)]
pub struct ListFilter {
    /// Only rows of this conflict kind.
    pub kind: Option<IntegrityKind>,
    /// `Some(true)` → pending only (resolution IS NULL).
    /// `Some(false)` → resolved only.
    /// `None` → both.
    pub pending: Option<bool>,
}

/// Read rows from `integrity_warnings`, newest first.
pub fn list(conn: &Connection, filter: &ListFilter) -> Result<Vec<IntegrityWarning>> {
    list_rows(conn, filter)?
        .into_iter()
        .map(|row| row.map_err(|(_, e)| DatumError::Db(e)))
        .collect()
}

/// [`list`], with a row that does not decode given as its id and the reason
/// rather than failing the read, so `check` can report it.
pub fn list_rows(
    conn: &Connection,
    filter: &ListFilter,
) -> Result<Vec<std::result::Result<IntegrityWarning, (String, rusqlite::Error)>>> {
    let mut sql = String::from(
        "SELECT id, hid, entry_slug, local_entry, remote_entry, detected_at,
                resolution, resolved_at, detected_by, kind
         FROM integrity_warnings",
    );
    let mut clauses: Vec<String> = Vec::new();
    let mut binds: Vec<String> = Vec::new();
    // da-sidz: a warning's trigger entry (`entry_slug`) may since have been
    // soft-deleted. Once the row is tombstoned the integrity problem no
    // longer exists in the live dataset, so suppress its stored warning —
    // otherwise `datum check` keeps reporting (e.g.) a double-open after the
    // offending entry was deleted. Resolution by id still works: it goes
    // through `get_by_hid_or_id`, which is unfiltered.
    // A seek per warning, not the set of every tombstone (da-3zq6g).
    clauses.push(
        "NOT EXISTS (SELECT 1 FROM entries d WHERE d.slug = entry_slug AND d.deleted_at IS NOT NULL)"
            .to_string(),
    );
    if let Some(kind) = filter.kind {
        clauses.push(format!("kind = ?{}", binds.len() + 1));
        binds.push(kind.as_str().to_string());
    }
    match filter.pending {
        Some(true) => clauses.push("resolution IS NULL".to_string()),
        Some(false) => clauses.push("resolution IS NOT NULL".to_string()),
        None => {}
    }
    if !clauses.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&clauses.join(" AND "));
    }
    sql.push_str(" ORDER BY detected_at DESC, id DESC");

    let mut stmt = conn.prepare(&sql)?;
    let params_slice: Vec<&dyn rusqlite::ToSql> =
        binds.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
    let rows = stmt.query_map(params_slice.as_slice(), |row| {
        Ok(row_to_warning(row).map_err(|e| (row.get("id").unwrap_or_default(), e)))
    })?;
    rows.map(|r| r.map_err(DatumError::Db)).collect()
}

/// Fetch a single conflict by its hid or full id. Prefix match on `hid`
/// so the user can type the 5-char form.
pub fn get_by_hid_or_id(conn: &Connection, token: &str) -> Result<Option<IntegrityWarning>> {
    conn.query_row(
        "SELECT id, hid, entry_slug, local_entry, remote_entry, detected_at,
                resolution, resolved_at, detected_by, kind
         FROM integrity_warnings
         WHERE id = ?1 OR hid = ?1
         LIMIT 1",
        params![token],
        row_to_warning,
    )
    .optional()
    .map_err(DatumError::Db)
}

/// Mark a conflict resolved. Caller owns the transaction when applying any
/// side effects (e.g. closing the older ongoing block for `AutoCloseOlder`).
pub fn mark_resolved(
    conn: &Connection,
    id: &str,
    resolution: Resolution,
    when: Timestamp,
) -> Result<()> {
    let changed = conn.execute(
        r#"UPDATE integrity_warnings
           SET resolution = ?2, resolved_at = ?3
           WHERE id = ?1 AND resolution IS NULL"#,
        params![id, resolution.as_str(), when.to_rfc3339()],
    )?;
    if changed == 0 {
        return Err(DatumError::NotFound(format!(
            "no pending conflict with id {id}"
        )));
    }
    Ok(())
}

fn row_to_warning(row: &rusqlite::Row<'_>) -> rusqlite::Result<IntegrityWarning> {
    let local_json: String = row.get("local_entry")?;
    let local_entry: Entry = serde_json::from_str(&local_json).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })?;
    let remote_entry: Option<Entry> = row
        .get::<_, Option<String>>("remote_entry")?
        .map(|s| serde_json::from_str::<Entry>(&s))
        .transpose()
        .map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
        })?;
    let detected_at = parse_utc(&row.get::<_, String>("detected_at")?).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.into())
    })?;
    let resolved_at = row
        .get::<_, Option<String>>("resolved_at")?
        .map(|s| parse_utc(&s))
        .transpose()
        .map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.into())
        })?;
    let detected_by_str: String = row.get("detected_by")?;
    let detected_by: DetectedBy = detected_by_str.parse().map_err(|e: String| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.into())
    })?;
    let kind_str: String = row.get("kind")?;
    let kind: IntegrityKind = kind_str.parse().map_err(|e: String| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.into())
    })?;
    Ok(IntegrityWarning {
        id: row.get("id")?,
        hid: row.get("hid")?,
        entry_slug: row.get("entry_slug")?,
        local_entry,
        remote_entry,
        detected_at,
        resolution: row.get("resolution")?,
        resolved_at,
        detected_by,
        kind,
    })
}

/// Default delay (in seconds) before a pending conflict becomes eligible
/// for the auto-resolver — gives the user time to self-correct before
/// the heuristic fires. Overridable on `datum conflicts auto-resolve`.
pub const AUTO_RESOLVE_MIN_AGE_SECS: i64 = 60;

/// The pending conflicts auto-resolution takes now: those older than
/// `min_age_secs` that one of its rules resolves. Read before the write
/// lock; [`auto_resolve`] writes them (da-8i7f0).
///
/// Rules:
/// - `DoubleOpen`: close the older ongoing entry at the newer one's
///   `at`. Records a `user_edit` on the older entry and marks
///   the conflict `auto_close_older`.
/// - `OrphanEnd` / `Overlap` / `SameStateRepeat` / `LastStateMismatch`:
///   no auto-rule. The user must resolve manually — either of those
///   patterns can be deliberate (e.g. logging a stop on a field tracked
///   only via stops, or two adjacent gym sessions).
pub fn auto_resolvable(
    conn: &Connection,
    now: Timestamp,
    min_age_secs: i64,
) -> Result<Vec<IntegrityWarning>> {
    let cutoff = now.plus(-SignedDuration::from_secs(min_age_secs.max(0)));
    let pending = list(
        conn,
        &ListFilter {
            kind: Some(IntegrityKind::DoubleOpen),
            pending: Some(true),
        },
    )?;
    Ok(pending
        .into_iter()
        .filter(|c| c.detected_at <= cutoff && c.remote_entry.is_some())
        .collect())
}

/// Close the older entry of each of `pending` ([`auto_resolvable`]'s) and
/// mark it resolved, inside the caller's transaction.
pub fn auto_resolve(
    db: &crate::db::Db,
    conn: &Connection,
    now: Timestamp,
    pending: Vec<IntegrityWarning>,
) -> Result<Vec<IntegrityWarning>> {
    let mut applied = Vec::new();
    for c in pending {
        let Some(older) = c.remote_entry.as_ref() else {
            continue;
        };
        close_older_at(db, older, c.local_entry.at.as_ref())?;
        mark_resolved(conn, &c.id, Resolution::AutoCloseOlder, now)?;
        applied.push(get_by_hid_or_id(conn, &c.id)?.expect("just-resolved row"));
    }
    Ok(applied)
}

/// The instant the row closed at `at` may actually store. `at` itself
/// whenever it is free, and one millisecond earlier when a live row on
/// `field` already holds it — da-ga8b gives one instant on a field to one
/// live row, and the row that closes `older` is usually the very row that
/// occupies `at` (a double-open closes the older AT the newer's instant).
/// A millisecond is the slug's own resolution, so the stepped-back end
/// keys a distinct slug too. Blocks are half-open in every renderer, so
/// "ends where the next one opens" and "ends the millisecond before" draw
/// the same picture.
fn free_end_instant(
    conn: &Connection,
    field: &str,
    exclude_hid: &str,
    at: &crate::time::DatumTime,
) -> Result<crate::time::DatumTime> {
    let taken: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM entries \
          WHERE field = ?1 AND at = ?2 AND hid <> ?3 \
            AND deleted_at IS NULL AND superseded_by IS NULL)",
        params![field, at.utc().to_rfc3339(), exclude_hid],
        |r| r.get(0),
    )?;
    if !taken {
        return Ok(at.clone());
    }
    let stepped = at.plus(-SignedDuration::from_millis(1));
    Ok(
        crate::time::DatumTime::from_stored(stepped, at.offset_minutes(), at.timezone())
            .with_uncertainty(at.uncertainty.clone()),
    )
}

/// Close the open block `older` at `at`: it began at `older.at`
/// and ends at `at`, which under da-zwct makes `at` the row's new
/// `at` — a block stores its trailing edge — and `dur` the span
/// `at − older.at` that precedes it (clamped non-negative).
/// Records the pre-update state in `entry_history` so the resolution is
/// reversible, and rekeys a `%at%` slug through the shared
/// auto-reinterp path, since the row's stored instant moves. Silently
/// no-ops when `at` or `older.at` is missing — the caller's
/// resolver still marks the conflict resolved.
///
/// Runs inside whatever transaction the caller has already opened on
/// `db`'s connection and never begins or commits one itself.
pub(crate) fn close_older_at(
    db: &crate::db::Db,
    older: &Entry,
    at: Option<&crate::time::DatumTime>,
) -> Result<()> {
    let Some(at) = at else {
        return Ok(());
    };
    let Some(start) = older.at.as_ref() else {
        return Ok(());
    };
    let end = free_end_instant(db.conn(), &older.field, older.hid.as_str(), at)?;
    let dur = end.since(start);

    let mut updated = older.clone();
    updated.dur = Some(crate::dur::Dur::of(dur));
    updated.at = Some(end.clone());
    updated.verb = if dur.is_zero() {
        Verb::Point
    } else {
        Verb::Block
    };
    updated.modify_time = now_timestamp();

    db.save_existing_entry_with_auto_reinterp_kind_in_tx(
        &older.slug,
        updated,
        crate::field_spec::DEFAULT_ID_DELIMITER,
        crate::history::ChangeKind::UserEdit,
    )?;
    Ok(())
}

/// Count of live "open" entries on `field` — Switch state=Bool(true)
/// transitions that haven't been balanced by a Switch state=Bool(false).
/// The result is `max(0, opens − closes)`. The `datum now` view uses
/// this to decide whether to print the overlap banner.
pub fn open_entries_for_field(conn: &Connection, field: &str) -> Result<u32> {
    // da-c8mh: a TRACK document sits in `false`, but declaring a field is
    // not closing it.
    let mut stmt = conn.prepare(&format!(
        "SELECT state FROM entries
           WHERE field = ?1
             AND deleted_at IS NULL AND superseded_by IS NULL
             AND verb = 'switch'
             AND state IS NOT NULL
             AND {}",
        crate::track::NOT_A_DECLARATION_SQL
    ))?;
    let rows = stmt.query_map(params![field], |row| row.get::<_, String>(0))?;

    let mut opens: i64 = 0;
    let mut closes: i64 = 0;
    for row in rows {
        let raw = row.map_err(DatumError::Db)?;
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let normalized = crate::state::normalize_state(&value).to_json();
        if is_open_state(&normalized) {
            opens += 1;
        } else if is_close_state(&normalized) {
            closes += 1;
        }
    }
    Ok((opens - closes).max(0) as u32)
}

#[cfg(test)]
mod tests {
    //! D5 invariants under v3 verbs (da-nm5b). Ported from the
    //! `#[cfg(any())]` module deleted in fdb2851 — the legacy
    //! `Verb::Start` / `Verb::Stop` / `Verb::Block` are gone, so the
    //! "start" pattern is now `Switch` + `state=Bool(true)`, "stop" is
    //! `Switch` + `state=Bool(false)`, and a closed block carries a
    //! `dur` so `derive_verb` storage-canonicalizes it as `block`.
    use super::*;
    use crate::db::Db;
    use crate::test_util::entry_builder;
    use crate::time::DatumTime;
    use serde_json::json;

    fn ts(seconds_ago: i64) -> DatumTime {
        DatumTime::from_stored(
            now_timestamp() - SignedDuration::from_secs(seconds_ago),
            0,
            Some("UTC"),
        )
    }

    /// A row stored past jiff's calendar, whose edge every read of it is
    /// at, keeps its text, and no step before or after that edge panics.
    #[test]
    fn a_row_past_the_calendar_is_read_and_checked_at_its_edge() {
        let db = Db::open_in_memory().unwrap();
        for text in ["9999-12-31T10:00:00+00:00", "-9999-01-01T10:00:00+00:00"] {
            let utc: crate::time::Instant = text.parse().unwrap();
            let at = DatumTime::from_stored(utc, 0, Some("UTC"));
            let dur = crate::dur::Dur::parse("PT30M");
            let state = Some(json!("on"));
            let e = Entry::new("walk", Verb::Switch, state, None, Some(at), dur, "d");
            db.insert_entry(&e).unwrap();
            let read = db.get_entry(e.hid.as_str()).unwrap();
            assert_eq!(read.at.as_ref().unwrap().utc().to_rfc3339(), text);
            let edge = read.leading_edge_utc().unwrap();
            repeats_from(db.conn(), "walk", edge).unwrap();
            repeats_between(db.conn(), edge, Timestamp::MAX).unwrap();
            db.state_at("walk", edge).unwrap();
        }
        assert_eq!(list_repeats(db.conn(), None).unwrap().len(), 0);
    }

    /// The invariant D5 protects: every insert lands, even patterns
    /// that violate "normal" state consistency (double-open, orphan
    /// stop, overlapping blocks). The post-write hook may file
    /// conflict rows, but it MUST NOT refuse the insert.
    #[test]
    fn insert_always_succeeds_regardless_of_state_consistency() {
        let db = Db::open_in_memory().unwrap();

        // Double-open: two state=true switches on the same field.
        entry_builder("workout")
            .state(json!(true))
            .time_start(ts(300))
            .insert(&db);
        entry_builder("workout")
            .state(json!(true))
            .time_start(ts(60))
            .insert(&db);

        // Orphan stop: a state=false switch on a never-opened field.
        entry_builder("cooking")
            .state(json!(false))
            .time_start(ts(120))
            .insert(&db);

        // Overlapping blocks: two intervals on the same field that
        // share time. Both must land regardless.
        entry_builder("meeting")
            .state(json!(true))
            .time_start(ts(600))
            .time_end(ts(300))
            .insert(&db);
        entry_builder("meeting")
            .state(json!(true))
            .time_start(ts(500))
            .time_end(ts(200))
            .insert(&db);

        // All five entries should be present in the table.
        let entries = db.list_including_deleted().unwrap();
        let workout = entries.iter().filter(|e| e.field == "workout").count();
        let cooking = entries.iter().filter(|e| e.field == "cooking").count();
        let meeting = entries.iter().filter(|e| e.field == "meeting").count();
        assert_eq!(workout, 2, "both double-opens land");
        assert_eq!(cooking, 1, "orphan stop lands");
        assert_eq!(meeting, 2, "both overlapping blocks land");
    }

    /// da-0lful: a day's [`findings_between`], read off the window, are
    /// the whole history's [`Pending::findings`] in that day — over
    /// switches, starts and ends, and blocks crossing midnight, some longer
    /// than a day.
    #[test]
    fn findings_between_is_pending_findings_in_the_window() {
        let db = Db::open_in_memory().unwrap();
        let t0 = now_timestamp() - SignedDuration::from_hours(288);
        let utc = |minutes: i64| t0 + SignedDuration::from_mins(minutes);
        let mut seed = 7u64;
        let mut next = |n: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        let mut at = 0;
        while at < 10 * 24 * 60 {
            at += 20 + next(200) as i64;
            let field = ["mood", "work", "room"][next(3) as usize];
            let state =
                [json!("a"), json!("b"), json!(true), json!(false)][next(4) as usize].clone();
            let entry = entry_builder(field).state(state).time_start_utc(utc(at));
            match next(4) {
                // A block, up to a day and a half long.
                0 => entry.time_end_utc(utc(at + 30 + next(2160) as i64)),
                _ => entry,
            }
            .insert(&db);
        }
        let all = pending(db.conn(), None).unwrap().findings();
        assert!(
            all.len() > 20,
            "the fixture finds enough to compare: {}",
            all.len()
        );
        for day in 0..11 {
            let (from, until) = (
                t0 + SignedDuration::from_hours(24 * day),
                t0 + SignedDuration::from_hours(24 * day + 1),
            );
            let key = |f: &Finding| (f.at, f.field.clone(), f.what);
            let mut whole: Vec<_> = (all.iter())
                .filter(|f| (from..until).contains(&f.at))
                .map(key)
                .collect();
            let mut window: Vec<_> = (findings_between(db.conn(), from, until).unwrap().iter())
                .map(key)
                .collect();
            whole.sort();
            window.sort();
            assert_eq!(window, whole, "day {day}");
        }
    }

    /// da-rryi4: what `datum check` reads again where a field changed at
    /// or after an instant, [`repeats_from`] it, and the repeats the last
    /// run found before where it says it began, are the whole field's
    /// [`list_repeats`] after the change, spans and all: over a field of short runs, one in
    /// a single state throughout, starts and ends with blocks up to three
    /// days long, and one of moments alone. And it reads back no further
    /// than a short run's start. [`repeats_among`] the whole table's rows
    /// is [`list_repeats`] too.
    #[test]
    fn repeats_from_and_the_repeats_before_it_are_the_whole_fields() {
        let db = Db::open_in_memory().unwrap();
        let t0 = now_timestamp() - SignedDuration::from_hours(1440);
        let utc = |minutes: i64| t0 + SignedDuration::from_mins(minutes);
        let mut seed = 11u64;
        let mut next = |n: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        let mut at = 0;
        while at < 50 * 24 * 60 {
            at += 30 + next(300) as i64;
            let (field, state) = match next(4) {
                0 => ("mood", [json!("a"), json!("b")][next(2) as usize].clone()),
                1 => ("room", json!("x")),
                2 => ("work", json!(next(2) == 0)),
                _ => {
                    let mut e = entry_builder("coffee").time_start_utc(utc(at)).build();
                    e.dur = crate::dur::Dur::parse("MOMENT");
                    db.insert_entry(&e).unwrap();
                    continue;
                }
            };
            let entry = entry_builder(field).state(state).time_start_utc(utc(at));
            match (field, next(3)) {
                ("work", 0) => entry.time_end_utc(utc(at + 30 + next(3 * 24 * 60) as i64)),
                _ => entry,
            }
            .insert(&db);
        }
        // Rows the SQL leaves out: deleted, set aside by a merge, a declaration.
        db.conn()
            .execute_batch(
                "UPDATE entries SET deleted_at = create_time WHERE rowid % 17 = 3;
                 UPDATE entries SET superseded_by = (SELECT min(hid) FROM entries)
                  WHERE rowid % 23 = 5;
                 UPDATE entries SET extra_metadata = json_object('track', 'switch')
                  WHERE rowid % 29 = 7;",
            )
            .unwrap();
        let key = |r: &Repeat| (r.entry.hid.to_string(), r.span);
        // From the rows `datum check`'s walk read, the same as from the SQL.
        let among: Vec<_> = repeats_among(&db.list_including_deleted().unwrap())
            .iter()
            .map(key)
            .collect();
        let whole: Vec<_> = list_repeats(db.conn(), None)
            .unwrap()
            .iter()
            .map(key)
            .collect();
        assert!(whole.len() > 20, "{}", whole.len());
        assert_eq!(among, whole);
        let repeats = |field: &str| list_repeats(db.conn(), Some(&[field.to_string()])).unwrap();
        for field in ["mood", "room", "work", "coffee"] {
            let was = repeats(field);
            assert!(
                field == "coffee" || was.len() > 5,
                "{field}: the fixture repeats enough to compare: {}",
                was.len()
            );
            for probe in 0..100 {
                // The field's first row from here on, changed: its state
                // turned over, or every other time deleted.
                let sql = "SELECT hid, state FROM entries WHERE field = ?1 AND at >= ?2
                           AND deleted_at IS NULL ORDER BY at LIMIT 1";
                let after = (t0 + SignedDuration::from_hours(12 * probe)).to_rfc3339();
                let Some((hid, state)) = (db.conn())
                    .query_row(sql, params![field, after], |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
                    })
                    .optional()
                    .unwrap()
                else {
                    continue;
                };
                let row = (db.entries_of(std::slice::from_ref(&hid)).unwrap()).remove(0);
                let edge = row.leading_edge_utc().unwrap();
                db.conn().execute_batch("SAVEPOINT probe").unwrap();
                let turned = match state.as_deref() {
                    Some("\"a\"") => "'\"b\"'",
                    Some("\"x\"") => "'\"y\"'",
                    Some("true") => "'false'",
                    _ => "'\"a\"'",
                };
                let change = match probe % 2 {
                    0 => format!("state = {turned}"),
                    _ => "deleted_at = create_time".to_string(),
                };
                let sql = format!("UPDATE entries SET {change} WHERE hid = ?1");
                db.conn().execute(&sql, params![hid]).unwrap();

                let (begins, found) = repeats_from(db.conn(), field, edge).unwrap();
                assert!(begins <= edge, "{field} at {edge}: begins {begins}");
                if field == "mood" && (5..90).contains(&probe) {
                    assert!(
                        edge - begins < SignedDuration::from_hours(240),
                        "{field} at {edge}: {begins}"
                    );
                }
                let mut read: Vec<_> = (was.iter())
                    .filter(|r| r.entry.leading_edge_utc().is_some_and(|t| t < begins))
                    .map(key)
                    .collect();
                for r in &found {
                    assert!(r.entry.leading_edge_utc().is_some_and(|t| t >= begins));
                }
                read.extend(found.iter().map(key));
                read.sort();
                let mut whole: Vec<_> = repeats(field).iter().map(key).collect();
                whole.sort();
                assert_eq!(read, whole, "{field}: {change} at {edge}");
                db.conn()
                    .execute_batch("ROLLBACK TO probe; RELEASE probe")
                    .unwrap();
            }
        }
    }

    /// Writing an overlapping block files exactly one `overlap`
    /// conflict via the post-write hook. The original insert still
    /// succeeds — only the conflict queue is touched.
    #[test]
    fn post_write_hook_detects_overlap() {
        let db = Db::open_in_memory().unwrap();
        entry_builder("meeting")
            .state(json!(true))
            .time_start(ts(600))
            .time_end(ts(300))
            .insert(&db);
        entry_builder("meeting")
            .state(json!(true))
            .time_start(ts(500))
            .time_end(ts(200))
            .insert(&db);

        let rows = db
            .list_integrity_warnings(&ListFilter {
                kind: Some(IntegrityKind::Overlap),
                pending: Some(true),
            })
            .unwrap();
        assert_eq!(rows.len(), 1, "exactly one overlap conflict filed");
        let c = &rows[0];
        assert_eq!(c.kind, IntegrityKind::Overlap);
        assert_eq!(c.detected_by, DetectedBy::LocalValidator);
        assert!(
            c.remote_entry.is_some(),
            "overlap carries the older block as counterpart"
        );
    }

    // ── da-ju71.5: full-StateValue equality for repeated-state checks ─────

    /// Two `Structured` states that share `.id` but differ on extras must
    /// NOT count as the same state — `drive car` and `ride car` are
    /// different things even though both name `car`.
    #[test]
    fn structured_states_with_same_id_different_extras_dont_share() {
        let drive = json!({"id": "car", "role": "driver"});
        let ride = json!({"id": "car", "role": "passenger"});
        assert!(
            !states_share_element(&drive, &ride),
            "structured states with same .id but different extras must not share",
        );
        assert!(
            !states_equal_set_aware(&drive, &ride),
            "structured states with same .id but different extras must not be equal",
        );
    }

    /// The mirror case: identical Structured states ARE the same state.
    #[test]
    fn identical_structured_states_share_and_are_equal() {
        let a = json!({"id": "car", "role": "driver"});
        let b = json!({"id": "car", "role": "driver"});
        assert!(states_share_element(&a, &b));
        assert!(states_equal_set_aware(&a, &b));
    }

    /// Scalar `Simple` vs `Structured` whose only field is the same id
    /// should *not* match — they're different shapes carrying different
    /// information (the structured form may carry extras down the line).
    #[test]
    fn simple_vs_structured_with_only_id_dont_share() {
        let simple = json!("car");
        let structured = json!({"id": "car"});
        assert!(!states_share_element(&simple, &structured));
        assert!(!states_equal_set_aware(&simple, &structured));
    }

    /// `Parallel` set semantics survive the StateValue rewrite: two arrays
    /// with overlapping elements share, disjoint arrays don't.
    #[test]
    fn parallel_sets_share_on_overlap_not_disjoint() {
        let ab = json!(["a", "b"]);
        let bc = json!(["b", "c"]);
        let de = json!(["d", "e"]);
        assert!(states_share_element(&ab, &bc), "overlap on 'b'");
        assert!(!states_share_element(&ab, &de), "disjoint sets");
    }

    /// Multiset equality on `Parallel` is order-insensitive but element-
    /// strict — `[a, b]` equals `[b, a]` but not `[a, c]`.
    #[test]
    fn parallel_equal_set_aware_is_order_insensitive() {
        assert!(states_equal_set_aware(
            &json!(["a", "b"]),
            &json!(["b", "a"])
        ));
        assert!(!states_equal_set_aware(
            &json!(["a", "b"]),
            &json!(["a", "c"])
        ));
    }

    /// A Structured element inside a Parallel still requires full structural
    /// equality. `[drive_car]` and `[ride_car]` don't share even though both
    /// elements have `id=car`.
    #[test]
    fn parallel_of_structured_uses_full_equality() {
        let drive_set = json!([{"id": "car", "role": "driver"}]);
        let ride_set = json!([{"id": "car", "role": "passenger"}]);
        assert!(!states_share_element(&drive_set, &ride_set));
        assert!(!states_equal_set_aware(&drive_set, &ride_set));
    }

    // ─── da-j8cu: batched detection ──────────────────────────────────────

    /// A batch shaped like a sync pull: two fields, a double-open pair, an
    /// orphan end, and a pair of overlapping blocks. Returned already
    /// applied (as `apply_changeset` would leave them) so detection can run
    /// over the finished table.
    fn applied_pull_batch(db: &Db) -> Vec<Entry> {
        // Fixed, not `now`: the two DBs this builds must produce slug-for-slug
        // identical batches for the comparison below to mean anything.
        let base: Timestamp = "2026-04-01T09:00:00Z".parse().unwrap();
        let mut batch = vec![
            entry_builder("workout")
                .verb(Verb::Switch)
                .state(json!(true))
                .time_start_utc(base)
                .build(),
            // Double-open: opens a field that the row above already opened.
            entry_builder("workout")
                .verb(Verb::Switch)
                .state(json!(true))
                .time_start_utc(base + SignedDuration::from_mins(10))
                .build(),
            // Orphan end: a close on a field with no history at all.
            entry_builder("cooking")
                .verb(Verb::Switch)
                .state(json!(false))
                .time_start_utc(base + SignedDuration::from_mins(20))
                .build(),
            entry_builder("meeting")
                .verb(Verb::Block)
                .time_start_utc(base)
                .time_end_utc(base + SignedDuration::from_mins(60))
                .build(),
            // Overlap: shares the middle half-hour with the block above.
            entry_builder("meeting")
                .verb(Verb::Block)
                .time_start_utc(base + SignedDuration::from_mins(30))
                .time_end_utc(base + SignedDuration::from_mins(90))
                .build(),
        ];
        // The bulk door skips detection, which is exactly the sync shape:
        // rows land first, warnings are filed afterwards.
        db.insert_entries_bulk(&batch, crate::db::ConflictStrategy::Ignore, &mut |_| {})
            .unwrap();
        for entry in &mut batch {
            *entry = db.get_entry(&entry.slug).unwrap();
        }
        batch
    }

    fn summarize(warnings: &[IntegrityWarning]) -> Vec<(IntegrityKind, String, Option<Slug>)> {
        warnings
            .iter()
            .map(|w| {
                (
                    w.kind,
                    w.entry_slug.to_string(),
                    w.remote_entry.as_ref().map(|e| e.slug.clone()),
                )
            })
            .collect()
    }

    /// The batched door files exactly what the per-entry door files, kind
    /// for kind and counterpart for counterpart. This is the contract that
    /// lets sync pull use it — the speedup must cost no detection.
    #[test]
    fn batched_detection_matches_per_entry_detection() {
        let per_entry_db = Db::open_in_memory().unwrap();
        let batch = applied_pull_batch(&per_entry_db);
        let mut one_at_a_time = Vec::new();
        for entry in &batch {
            one_at_a_time.extend(
                detect_for_entry(per_entry_db.conn(), entry, DetectedBy::SyncPull).unwrap(),
            );
        }

        let batched_db = Db::open_in_memory().unwrap();
        let same_batch = applied_pull_batch(&batched_db);
        let batched =
            detect_for_entries(batched_db.conn(), &same_batch, DetectedBy::SyncPull).unwrap();

        assert!(
            !one_at_a_time.is_empty(),
            "fixture must actually trigger detection, else this proves nothing"
        );
        assert_eq!(summarize(&batched), summarize(&one_at_a_time));
    }

    /// The point of the batch: the field's history is read once for the
    /// whole batch, not once per entry. Counted through SQLite's authorizer,
    /// which fires per column read at prepare time — so a per-entry scan
    /// shows up as a count that grows with the batch, and the batched one
    /// does not. Without this, a first sync of a real history is quadratic
    /// and looks hung (da-j8cu).
    #[test]
    fn detection_reads_each_field_once_per_batch() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        fn entry_reads_for_batch(size: usize) -> usize {
            let mut db = Db::open_in_memory().unwrap();
            let base = now_timestamp() - SignedDuration::from_hours(6);
            let batch: Vec<Entry> = (0..size)
                .map(|i| {
                    entry_builder("mood")
                        .verb(Verb::Switch)
                        .state(json!(format!("s{i}")))
                        .time_start_utc(base + SignedDuration::from_mins(i as i64))
                        .build()
                })
                .collect();
            db.insert_entries_bulk(&batch, crate::db::ConflictStrategy::Ignore, &mut |_| {})
                .unwrap();

            let reads = Arc::new(AtomicUsize::new(0));
            let counter = Arc::clone(&reads);
            db.conn_mut()
                .authorizer(Some(
                    move |ctx: rusqlite::hooks::AuthContext<'_>| -> rusqlite::hooks::Authorization {
                        if let rusqlite::hooks::AuthAction::Read { table_name, .. } = ctx.action {
                            if table_name == "entries" {
                                counter.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        rusqlite::hooks::Authorization::Allow
                    },
                ))
                .unwrap();
            detect_for_entries(db.conn(), &batch, DetectedBy::SyncPull).unwrap();
            db.conn_mut()
                .authorizer(None::<fn(rusqlite::hooks::AuthContext<'_>) -> _>)
                .unwrap();
            reads.load(Ordering::Relaxed)
        }

        let small = entry_reads_for_batch(8);
        let large = entry_reads_for_batch(64);
        assert_eq!(
            small, large,
            "reads of `entries` must not grow with the batch — one snapshot per field"
        );
    }
}
