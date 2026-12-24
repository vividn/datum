//! The `integrity` checker: the pending stored warnings, the live repeated
//! states (da-acft) and the contested keys sync left (da-05rkv). SQLite's own
//! check of the file reads every page, so it is `datum db`'s (da-rryi4).

use std::collections::BTreeSet;

use anyhow::Result;
use datum_core::db::Db;
use datum_core::entry::Entry;
use datum_core::integrity::Pending;
use datum_core::time::DatumTime;
use datum_parse::time::chrono_compat::{duration, timestamp, utc};
use datum_parse::time::TimestampExt;
use jiff::Timestamp;
use serde_json::Value as JsonValue;

use super::kept::Plan;
use super::{
    render_flagged_block, render_state_for_flag, rows_with, Domain, FlaggedEntry, Issue,
    IssueExample, Severity, Source,
};

/// Surface pending rows from `integrity_warnings` (`resolution IS NULL`)
/// plus the live `repeated_state` computation. These are local
/// data-integrity findings (filed by the post-insert validator or
/// derived live from current entries), not cross-device sync
/// conflicts. The canonical scenario is a repeated state where the
/// user forgot to log an intermediate transition; the fix is usually
/// `datum switch <field> <state> -t -<n>` to backfill the missing
/// entry.
///
/// Resolved rows (`resolution IS NOT NULL`) are excluded — the user
/// already triaged them. The detection cost is already paid in the
/// insert path; this checker just makes the queue visible alongside
/// other `datum check` findings.
///
/// da-acft: `repeated_state` is computed live from the `entries`
/// table via [`integrity::list_repeated_states`] rather than read
/// from `integrity_warnings`. Stored same_state_repeat rows are no
/// longer written at insert (m27→28 cleans up stale ones), so when a
/// user backfills the missing transition or deletes the duplicate
/// the warning vanishes on the next `datum check` — there's no
/// stored row left behind.
#[cfg(test)]
pub(super) fn collect_integrity_warnings(db: &Db) -> Result<Vec<Issue>> {
    // da-0lful: what the dayview marks, read once for both.
    integrity_issues(db, datum_core::integrity::pending(db.conn(), None)?, None)
}

/// What the integrity checker reads (da-3zq6g): every field's repeats, or
/// those kept from the last run and those of the fields changed since, each
/// read from the stretch of its field a change can reach (da-rryi4): from
/// where the state in force before its earliest change began, back past any
/// block that change may have moved. From scratch, `walked`, every row of
/// the table where the walk read them, is read and not the table again. And
/// what to keep: each repeat, `[hid, from, to]`.
pub(super) fn integrity_pending(
    db: &Db,
    plan: &Plan,
    walked: Option<&[Entry]>,
) -> Result<(Pending, Vec<String>)> {
    use datum_core::integrity::{pending, repeats_from, Repeat, BLOCK_REACH};
    use std::collections::BTreeMap;
    type Kept = (
        String,
        Option<chrono::DateTime<chrono::Utc>>,
        Option<chrono::DateTime<chrono::Utc>>,
    );
    let (mut found, kept) = match plan.since(db, "integrity") {
        None => match walked {
            Some(walked) => {
                let mut found = pending(db.conn(), Some(&[]))?;
                found.repeats = datum_core::integrity::repeats_among(walked);
                (found, Vec::new())
            }
            None => (pending(db.conn(), None)?, Vec::new()),
        },
        Some((kept, changed)) => {
            let changed: Vec<_> = changed.into_iter().filter(|c| !c.1.is_empty()).collect();
            // A row's leading edge, where it was and where it is: its `at`
            // less its duration, as long as it is now and no shorter than
            // the dayview's reach for a block. `None`, a change at no
            // instant (a spec, a timeless row), is the whole field.
            let hids: Vec<String> = changed.iter().map(|c| c.0.clone()).collect();
            let durs: BTreeMap<String, chrono::Duration> = (db.entries_of(&hids)?.into_iter())
                .map(|e| (e.hid.to_string(), duration(e.elapsed())))
                .collect();
            let mut edges: BTreeMap<String, Option<chrono::DateTime<chrono::Utc>>> =
                BTreeMap::new();
            for (hid, field, at) in changed {
                let edge = at.parse::<chrono::DateTime<chrono::Utc>>().ok().map(|at| {
                    let dur = durs.get(&hid).copied().unwrap_or_default();
                    at - dur.max(duration(BLOCK_REACH))
                });
                let was = edges.entry(field).or_insert(edge);
                *was = was.zip(edge).map(|(a, b)| a.min(b));
            }
            let mut found = pending(db.conn(), Some(&[]))?;
            // Where each changed field was read from, `None` all of it.
            let mut read: BTreeMap<String, Option<chrono::DateTime<chrono::Utc>>> = BTreeMap::new();
            for (field, edge) in edges {
                let (from, repeats) = match edge {
                    Some(edge) => {
                        let (from, repeats) = repeats_from(db.conn(), &field, timestamp(edge))?;
                        (Some(from), repeats)
                    }
                    None => (
                        None,
                        datum_core::integrity::list_repeats(
                            db.conn(),
                            Some(std::slice::from_ref(&field)),
                        )?,
                    ),
                };
                found.repeats.extend(repeats);
                read.insert(field, from.map(utc));
            }
            let kept: Vec<Kept> = kept
                .iter()
                .filter_map(|k| serde_json::from_str(k).ok())
                .collect();
            let hids: Vec<String> = kept.iter().map(|k| k.0.clone()).collect();
            let rows: std::collections::HashMap<String, Entry> =
                (db.entries_of(&hids)?.into_iter())
                    .map(|e| (e.hid.to_string(), e))
                    .collect();
            let unchanged = (kept.into_iter())
                .filter_map(|(hid, from, to)| {
                    let entry = rows.get(&hid)?.clone();
                    let before = |from: &Option<chrono::DateTime<chrono::Utc>>| {
                        let edge = entry.leading_edge_utc();
                        from.zip(edge)
                            .is_some_and(|(from, edge)| edge < timestamp(from))
                    };
                    let span = from.map(|from| (timestamp(from), to.map(timestamp)));
                    // Kept: a repeat of a field no change reached, or one
                    // before where its changed field was read from.
                    (read.get(&entry.field).is_none_or(before)).then_some(Repeat { entry, span })
                })
                .collect();
            (found, unchanged)
        }
    };
    found.repeats.extend(kept);
    found.repeats.sort_by_cached_key(|r| {
        let e = &r.entry;
        (e.at.as_ref().map(|t| t.utc()), e.slug.to_string())
    });
    let kept = (found.repeats.iter())
        .filter_map(|r| {
            let (from, to) = r
                .span
                .map_or((None, None), |(from, to)| (Some(utc(from)), to.map(utc)));
            serde_json::to_string(&(r.entry.hid.to_string(), from, to)).ok()
        })
        .collect();
    Ok((found, kept))
}

/// The integrity checker's issues from what it read, each drawing the first
/// `drawn` of its entries, or with `None` every one (da-rryi4).
pub(super) fn integrity_issues(
    db: &Db,
    found: Pending,
    drawn: Option<usize>,
) -> Result<Vec<Issue>> {
    use datum_core::integrity::{IntegrityKind, IntegrityWarning};
    // da-m34q7: a row that does not decode is a finding of its own, and the
    // rows that do are still checked.
    let mut pending = Vec::new();
    let mut unreadable = Vec::new();
    for row in found.stored {
        match row {
            Ok(warning) => pending.push(warning),
            Err((id, e)) => {
                // The decoder's own words, without SQLite's column wrapper.
                let why = std::error::Error::source(&e).map_or(e.to_string(), |s| s.to_string());
                unreadable.push(format!("  {id}: {why}"));
            }
        }
    }

    // Group pending warnings by kind; preserve insertion order within each
    // group so per-entry render output matches the queue order. A stored
    // SameStateRepeat is not among them — it's computed live below
    // (da-acft), and `pending` leaves out any row that slipped past the
    // cleanup migration.
    let mut by_kind: std::collections::BTreeMap<
        (&'static str, &'static str),
        Vec<&IntegrityWarning>,
    > = std::collections::BTreeMap::new();
    for w in &pending {
        by_kind
            .entry((w.kind.as_str(), w.detected_by.as_str()))
            .or_default()
            .push(w);
    }

    let mut issues = Vec::new();
    if !unreadable.is_empty() {
        let count = unreadable.len();
        issues.push(Issue {
            domain: Domain::Entries,
            severity: Severity::Error,
            category: "integrity_warning_unreadable",
            message: format!(
                "{count} stored integrity warning{s} cannot be read:\n{}",
                unreadable.join("\n"),
                s = if count == 1 { "" } else { "s" },
            ),
            count,
            example: None,
            entries: Vec::new(),
            rendered_block: String::new(),
        });
    }
    for (_, group) in by_kind {
        let first = group[0];
        let count = group.len();
        let kind = first.kind;
        let message = match kind {
            IntegrityKind::SameStateRepeat => format!(
                "{count} entr{y} repeat the prior state on their field. \
                 Look at the surrounding data; the right fix is usually a backfill (missing transition) \
                 or a delete (true duplicate).",
                y = if count == 1 { "y" } else { "ies" },
            ),
            IntegrityKind::DoubleOpen => format!(
                "{count} field{s} opened a second time while already open",
                s = if count == 1 { "" } else { "s" },
            ),
            IntegrityKind::OrphanEnd => format!(
                "{count} close{s} arrived on a field with no prior open",
                s = if count == 1 { "" } else { "s" },
            ),
            IntegrityKind::Overlap => format!(
                "{count} block{s} overlap another block on the same field",
                s = if count == 1 { "" } else { "s" },
            ),
            IntegrityKind::LastStateMismatch => format!(
                "{count} entr{y} carried a --last-state assertion that disagrees with history",
                y = if count == 1 { "y" } else { "ies" },
            ),
        };
        let (domain, category) = Source::Integrity(kind).section();
        // da-mkes: collect one FlaggedEntry per warning. The state column
        // gets a leading `!` for `repeated_state` rows so the human render
        // shares the same marker the live renderer uses for repeated
        // switches (qfv0).
        let mark_repeat = matches!(kind, IntegrityKind::SameStateRepeat);
        let entries: Vec<FlaggedEntry> = group
            .iter()
            .map(|w| {
                let state_str = match w.local_entry.state.as_ref() {
                    Some(v) => render_state_for_flag(v),
                    None => String::new(),
                };
                let state = if mark_repeat {
                    format!("!{state_str}")
                } else {
                    state_str
                };
                FlaggedEntry {
                    hid: w.hid.clone(),
                    field: w.local_entry.field.clone(),
                    state,
                }
            })
            .collect();
        // da-cr4n: pre-render the flagged entries through the same table
        // formatter `datum tail` uses, so column alignment, state-cell
        // background colour, and the `!` repeated-state marker render
        // identically. Re-fetch each trigger by slug so the entry carries
        // the canonical post-pivot columns (at, dur, etc.) —
        // `IntegrityWarning::local_entry` was reconstructed from the
        // table-stored JSON which `#[serde(skip)]`s the compat shims
        // (`start_time`, `entry_shape`, …) the renderer's extract path
        // still reads. `build_render_contexts` populates each row's
        // RenderContext from the field's state-event history, so
        // `is_state_repeat` fires on exactly the same shape as the
        // SameStateRepeat detector. Header suppressed — issue rows live
        // inside an already-introduced "[WARN]" block.
        let full_entries: Vec<Entry> = group
            .iter()
            .take(drawn.unwrap_or(usize::MAX))
            .filter_map(|w| db.get_entry(w.entry_slug.as_str()).ok())
            .collect();
        let rendered_block = render_flagged_block(db, &full_entries);
        issues.push(Issue {
            domain,
            severity: Severity::Warning,
            category,
            message,
            count,
            example: Some(IssueExample {
                id: Some(first.hid.clone()),
                field: Some(first.local_entry.field.clone()),
                detail: Some(format!(
                    "trigger slug={slug}  detected={detected}",
                    slug = first.entry_slug,
                    detected = first.detected_at.to_rfc3339(),
                )),
            }),
            entries,
            rendered_block,
        });
    }

    // da-acft: repeated_state is computed live so backfilling the
    // missing transition (or deleting the duplicate) makes the
    // warning disappear on the next run — there's no stored row to
    // mark resolved.
    issues.extend(collect_repeated_state_live(db, found.repeats, drawn)?);
    issues.extend(collect_sync_conflicts(db)?);
    Ok(issues)
}

/// da-05rkv: the entries whose ops leave a key contested — read off their
/// `conflicts` column, which the sync fold keeps, so it is the same on every
/// copy and goes when an edit that saw both sides arrives.
fn collect_sync_conflicts(db: &Db) -> Result<Option<Issue>> {
    let conflicted = db.sync_conflicts()?;
    let Some(first) = conflicted.first() else {
        return Ok(None);
    };
    let count = conflicted.len();
    let (domain, category) = Source::Conflicts.section();
    let keys = |e: &Entry| {
        let c = e.conflicts.as_ref().and_then(JsonValue::as_object);
        let keys: Vec<&str> = c.into_iter().flatten().map(|(k, _)| k.as_str()).collect();
        keys.join(", ")
    };
    Ok(Some(Issue {
        domain,
        severity: Severity::Warning,
        category,
        message: format!(
            "{count} entr{y} hold{s} values two copies set without seeing each other's; \
             `datum conflicts` lists each side and resolves them.",
            y = if count == 1 { "y" } else { "ies" },
            s = if count == 1 { "s" } else { "" },
        ),
        count,
        example: Some(IssueExample {
            id: Some(first.short_uid()),
            field: Some(first.field.clone()),
            detail: Some(format!("contested: {}", keys(first))),
        }),
        entries: conflicted
            .iter()
            .map(|e| FlaggedEntry {
                hid: e.hid.to_string(),
                field: e.field.clone(),
                state: keys(e),
            })
            .collect(),
        rendered_block: render_flagged_block(db, &conflicted),
    }))
}

/// The live `repeated_state` rows (da-acft) as one issue (da-wdfsw): each
/// repeated switch with the span it sits in, longest first, so a block left
/// open for days stands above a double switch seconds apart (da-vwymi), then
/// each repeated end, which is usually a duplicate.
fn collect_repeated_state_live(
    db: &Db,
    repeats: Vec<datum_core::integrity::Repeat>,
    drawn: Option<usize>,
) -> Result<Option<Issue>> {
    use datum_core::integrity::Repeat;
    use datum_parse::time::{format_human_duration, DurationPrecision};
    let (mut opens, closes): (Vec<Repeat>, Vec<Repeat>) =
        repeats.into_iter().partition(|r| r.span.is_some());
    let now = DatumTime::now().timestamp();
    type Span = (Timestamp, Option<Timestamp>);
    let secs = |(from, to): Span| (to.unwrap_or(now) - from).as_secs();
    opens.sort_by_key(|r| std::cmp::Reverse(r.span.map_or(0, secs)));
    let clock = |t: Timestamp| {
        let t = datum_core::time::Zone::host().local_naive(t);
        format!(
            "{} {}",
            datum_core::time::ymd(t.date()),
            t.strftime("%H:%M")
        )
    };
    let issue = |repeats: Vec<Repeat>, category, message: &dyn Fn(usize) -> String| {
        let first = repeats.first()?;
        let count = repeats.len();
        let state = |e: &Entry| {
            e.state
                .as_ref()
                .map(render_state_for_flag)
                .unwrap_or_default()
        };
        // One line under each tail row: the span, said once for the human
        // and once for the JSON, its state on one line as the span's is.
        let spans: Vec<Option<String>> = repeats
            .iter()
            .map(|r| {
                r.span.map(|(from, to)| {
                    format!(
                        "{} for {}: {} → {}",
                        state(&r.entry).replace('\n', "\\n"),
                        format_human_duration(secs((from, to)), DurationPrecision::Minutes),
                        clock(from),
                        to.map_or("now".to_string(), clock),
                    )
                })
            })
            .collect();
        // Only the rows drawn are cloned to draw: alone, `check` draws few.
        let n = drawn.unwrap_or(usize::MAX).min(repeats.len());
        let drawn: Vec<Entry> = repeats[..n].iter().map(|r| r.entry.clone()).collect();
        let rendered_block = rows_with(db, &drawn, &spans[..n]);
        Some(Issue {
            domain: Domain::Entries,
            severity: Severity::Warning,
            category,
            message: message(count),
            count,
            example: Some(IssueExample {
                id: Some(first.entry.short_uid()),
                field: Some(first.entry.field.clone()),
                detail: Some(format!("trigger slug={}", first.entry.slug)),
            }),
            entries: (repeats.iter().map(|r| &r.entry))
                .zip(spans)
                .map(|(e, span)| FlaggedEntry {
                    hid: e.hid.to_string(),
                    field: e.field.clone(),
                    state: format!("!{}", span.unwrap_or_else(|| state(e))),
                })
                .collect(),
            rendered_block,
        })
    };
    let one = |count: usize| count == 1;
    opens.extend(closes);
    Ok(issue(opens, "repeated_state", &|count| {
        format!(
            "{count} entr{} repeat{} the state {} field was already in: each switch with the \
             span it sits in, longest first, then each end. Before a repeated switch a close or \
             switch is usually MISSING, and `stats` counts the whole span as that state until it \
             is backfilled (`datum end <field> -t <when>`, or `datum switch <field> <state> -t \
             <when>`). A repeated end is usually a duplicate, which changes no state or `stats`; `datum del <hid>` clears one.",
            if one(count) { "y" } else { "ies" },
            if one(count) { "s" } else { "" },
            if one(count) { "its" } else { "their" },
        )
    }))
}

/// da-udkd3: each entry dated after its field's FINISHED, which a sync, a
/// restore or an import may bring though no write here makes one. The fields
/// read are every field the first time, then those finished at the last run
/// and those changed since; what is kept is the finished fields.
pub(super) fn after_finished(db: &Db, plan: &Plan) -> Result<Option<Issue>> {
    const KEPT: &str = "integrity_finished";
    let fields = plan.since(db, KEPT).map(|(kept, changed)| {
        (changed.into_iter().map(|(_, f, _)| f))
            .chain(kept)
            .filter(|f| !f.is_empty())
            .collect::<BTreeSet<String>>()
    });
    let (finished, after) = db.after_finished(fields.as_ref())?;
    plan.keep(db, KEPT, finished);
    let Some((_, finish)) = after.first() else {
        return Ok(None);
    };
    let rows = db.entries_of(&after.iter().map(|(h, _)| h.clone()).collect::<Vec<_>>())?;
    let count = rows.len();
    let (domain, category) = Source::AfterFinished.section();
    Ok(Some(Issue {
        domain,
        severity: Severity::Warning,
        category,
        message: format!(
            "{count} entr{y} dated after {its} field's FINISHED, which takes no entry after \
             it: delete {each}, or change the FINISH entry's state to false",
            y = if count == 1 { "y is" } else { "ies are" },
            each = if count == 1 { "it" } else { "each" },
            its = if count == 1 { "its" } else { "their" },
        ),
        count,
        example: rows.first().map(|e| IssueExample {
            id: Some(e.short_uid()),
            field: Some(e.field.clone()),
            detail: Some(format!("finished by {finish}")),
        }),
        entries: rows
            .iter()
            .map(|e| FlaggedEntry {
                hid: e.hid.to_string(),
                field: e.field.clone(),
                state: e
                    .state
                    .as_ref()
                    .map(render_state_for_flag)
                    .unwrap_or_default(),
            })
            .collect(),
        rendered_block: render_flagged_block(db, &rows),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::check::tests::t_at;
    use datum_core::verb::Verb;

    /// A day before year 0 is shown as it is stored, `-0044`.
    #[test]
    fn a_repeat_before_year_0_says_its_days_as_stored() {
        let db = Db::open_in_memory().unwrap();
        for day in ["-0044-03-15", "-0044-03-17"] {
            let e = Entry::new_legacy(
                "work",
                Verb::Switch,
                Some(serde_json::json!("on")),
                None,
                Some(t_at(&format!("{day}T12:00:00Z"))),
                None,
                "d1",
            );
            db.insert_entry(&e).unwrap();
        }
        let repeats = datum_core::integrity::list_repeats(db.conn(), None).unwrap();
        let issues = collect_repeated_state_live(&db, repeats, None).unwrap();
        let text = format!("{issues:?}");
        assert!(text.contains(": -0044-03-15 "), "{text}");
    }

    /// da_i7rc3i1k: a stored double_open is judged again at `check`, so an
    /// off backfilled between the two opens after the second was filed
    /// clears it, as a backfill clears a repeated_state.
    #[test]
    fn double_open_clears_when_user_backfills_the_off() {
        let db = Db::open_in_memory().unwrap();
        let switch = |state: bool, at: &str| {
            let e = Entry::new_legacy(
                "work",
                Verb::Switch,
                Some(serde_json::json!(state)),
                None,
                Some(t_at(at)),
                None,
                "d1",
            );
            db.insert_entry(&e).unwrap();
        };
        let double_open = |db: &Db| {
            (collect_integrity_warnings(db).unwrap().iter())
                .any(|i| i.category == "integrity_double_open")
        };
        switch(true, "2024-01-01T15:31:28+00:00");
        switch(true, "2024-01-01T17:28:06+00:00");
        assert!(double_open(&db), "the second on is filed as a double open");
        switch(false, "2024-01-01T16:59:50+00:00");
        assert!(!double_open(&db), "the backfilled off clears it");
    }
}
