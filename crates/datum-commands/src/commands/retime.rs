//! `datum retime [<id_or_slug>] [time]` — move an entry's at.
//!
//! da-rorg: retime aligns with the update/merge/delete/undo defaults —
//! a bare slug resolves to `_LAST`, and a missing time-args group means
//! "set to now". Time targeting is done through three layered paths:
//!
//! * `--offset <ISO>` — explicit duration shift (legacy).
//! * Time flags (`-t`/`-y`/`-q`/`-d`/`-D`) read from now, as a log's do
//!   (da-1f9d5): `-qqq` is 15 minutes ago, `-t 10:40` 10:40 today. A day
//!   alone (`-y`, `-d`) keeps the entry's clock (da-bjxr6).
//! * A positional alone (`retime <id> 1040`, `retime <id> -5`) is resolved
//!   against each entry's OWN at, in its own zone (da-jix52).
//! * With `-r/--relative` the flags are a pure shift of the entry's at:
//!   `-y` moves it a calendar day and keeps its clock, `-qqq` 15 minutes.

use anyhow::{Context, Result};
use datum_core::{
    db::{Db, RetimeFilter},
    entry::Entry,
    ids::{resolve_quickid_single, Hid, Slug},
    time::{parse_date, parse_time, DatumTime, TimeCtx},
};

use crate::args::{OutputFlagsExt, RetimeArgs};
use crate::commands::follow_zone::lived_zone;
use crate::commands::helpers::{
    registry_of, resolve_batch, unchanged, BatchMode, Failures, FieldName,
};
use crate::commands::log_core::{build_time_anchored, build_time_from_flags, zone_agrees};
use crate::commands::reading::which_reading;
use crate::commands::time_bounds::{parse_after, parse_before};
use crate::render::{show_retime, OutputArgs};

pub fn retime(mut args: RetimeArgs, db: &Db) -> Result<()> {
    let output = args.output()?;
    // da-rorg: slug defaults to `_LAST` (matching update/merge/delete/
    // undo) so a bare `datum retime` resolves the user's last touch.
    // Bulk filters (--field/--after/--before) stay as explicit
    // overrides that bypass the `_LAST` shorthand entirely.
    let want_bulk_filter = args.field.is_some() || args.after.is_some() || args.before.is_some();

    // Resolve the target entries. The default path (no --field/--after/
    // --before) routes through the comma-aware batch resolver so
    // `retime a,b,c` shifts every named entry — the same canonical path
    // del/update/get already share (da-obes). The bulk-filter path keeps
    // single-slug resolution: a comma list combined with --field/--after/
    // --before is out of scope.
    let (resolved_entries, token_errors): (Vec<Entry>, _) = if want_bulk_filter {
        let entry = args
            .slug
            .as_deref()
            .map(|raw| resolve_quickid_single(db, raw))
            .transpose()
            .map_err(anyhow::Error::from)?;
        (entry.into_iter().collect(), Vec::new())
    } else {
        let pattern = args
            .slug
            .as_deref()
            .unwrap_or(datum_core::ids::resolve::LAST_TOKEN);
        let (entries, token_errors) =
            resolve_batch(db, pattern, BatchMode::Live, FieldName::Newest);
        if let Some((_, err)) = token_errors.first() {
            // da-496ai: a lone unsigned number is an id since da-q1k4p,
            // so `retime 30` meant as the old shift lands here. With a
            // time arg (the positional among them) or a shift beside it,
            // the person was naming an entry, not asking for a shift.
            let hint = matches!(
                err.downcast_ref::<datum_core::error::DatumError>(),
                Some(datum_core::error::DatumError::NotFound(_))
            ) && args.time == Default::default()
                && args.offset.is_none()
                && !args.relative;
            if let Some(n) = pattern.parse::<i64>().ok().filter(|n| hint && *n >= 0) {
                anyhow::bail!("{err}\nhint: to shift _LAST by {n} minutes, write `retime +{n}`");
            }
        }
        (entries, token_errors)
    };
    // A bulk filter that selects nothing is refused once its rows are read.
    let mut failures = match want_bulk_filter {
        true => Failures::new(args.no_atomic),
        false => Failures::resolved(args.no_atomic, &resolved_entries, token_errors)?,
    };

    // da-uzxj integration: when the user defaulted to `_LAST` (no
    // explicit slug, no bulk filter), prompt before mutating if the
    // pointer is past the 15-minute protection window. Explicit slugs
    // and bulk filters skip the prompt entirely — the user named what
    // they wanted. retime has no `--force` flag today, so the prompt
    // is the only off-switch for the stale-default path.
    if !want_bulk_filter
        && args.slug.is_none()
        && !resolved_entries.is_empty()
        && !crate::commands::helpers::confirm_default_last_if_stale(
            db,
            /*explicit_id=*/ None,
            /*force=*/ false,
            "Retime",
            &resolved_entries,
        )?
    {
        println!("Aborted.");
        return Ok(());
    }

    let after_utc = args
        .after
        .as_deref()
        .map(parse_after)
        .transpose()
        .context("Invalid --after value")?;
    let before_utc = args
        .before
        .as_deref()
        .map(parse_before)
        .transpose()
        .context("Invalid --before value")?;

    // One selection filter per resolved entry on the default path; a
    // single filter (optional slug + field/time bounds) on the bulk path.
    // The shift then applies to every filter, so a comma list retimes all
    // named entries by the same amount.
    let slugs: Vec<Slug> = resolved_entries.into_iter().map(|e| e.slug).collect();
    let mut filters: Vec<RetimeFilter> = if want_bulk_filter {
        vec![RetimeFilter {
            slug_or_hid: slugs.first().map(Slug::as_str),
            field: args.field.as_deref(),
            after_utc,
            before_utc,
        }]
    } else {
        slugs
            .iter()
            .map(|s| RetimeFilter {
                slug_or_hid: Some(s.as_str()),
                ..RetimeFilter::default()
            })
            .collect()
    };

    // Under `--no-atomic` a bulk filter is its entries, each on its own.
    let selected: Vec<Hid> = match want_bulk_filter && args.no_atomic {
        true => (db.retime_targets(&filters)?.into_iter())
            .map(|e| e.hid)
            .collect(),
        false => Vec::new(),
    };
    if want_bulk_filter && args.no_atomic {
        anyhow::ensure!(!selected.is_empty(), "no entries retimed");
        filters = selected
            .iter()
            .map(|hid| RetimeFilter {
                slug_or_hid: Some(hid.as_str()),
                ..RetimeFilter::default()
            })
            .collect();
    }

    let several = !args.no_atomic && (want_bulk_filter || filters.len() > 1);

    // A `timezone` entry is in the zone it names (da-yw6o2), whatever `-z` says.
    if args.time.timezone.is_some() {
        let mut agreeing = Vec::with_capacity(filters.len());
        for filter in filters {
            let agrees = db
                .retime_targets(std::slice::from_ref(&filter))?
                .iter()
                .filter_map(datum_core::timezone_field::zone_it_names)
                .try_for_each(|zone| zone_agrees(&args.time, &zone));
            if failures.keep(named(&filter), agrees)?.is_some() {
                agreeing.push(filter);
            }
        }
        filters = agreeing;
    }

    // What was typed: a from-now read below fills `-z` with the lived zone.
    let zone_stated = args.time.timezone.is_some();

    // Path 1 — explicit ISO duration via --offset.
    if let Some(offset_str) = args.offset.as_deref() {
        let offset = datum_core::time::parse_duration(offset_str)
            .with_context(|| format!("Invalid --offset value '{offset_str}'"))?;
        return report(db, several, &filters, failures, &output, |f| {
            db.update_times(f, offset)
        });
    }

    // Path 2a — `-r/--relative` reads the time-args as a pure shift of
    // the entry's own time (-t -N → -N min, -y → the day before, -q → -5
    // min), which path 2b then builds per entry with the clock kept: a day
    // is a calendar day in the entry's zone, not 24 h (da-471ai). Absolute
    // clock/date forms (-t HH:MM, -d YYYY-MM-DD) are not meaningful as
    // shifts; reject them with a directive error rather than guessing.
    if args.relative {
        refuse_absolute(&args.time)?;
    }

    // Path 2c — `-T` takes the time away: the entry becomes a note
    // (da-1d0v2). The parser refuses it beside any other time arg.
    if args.time.omit_timestamp {
        return report(db, several, &filters, failures, &output, |f| db.clear_at(f));
    }

    // Path 2b — a target built from the time-args (da-1f9d5, vividn,
    // 2026-11-15: «retime -tttt should be absolute not relative … Only with
    // -rtttt should it be relative (or without flags and -3 minutes)»). A
    // time flag reads from now, as a log's does and in the zone a log's is
    // (da-s3773): `-qqq` is 15 minutes ago, `-t 10:40` 10:40 today. Under
    // `-r`, or a positional alone, each entry's own time stands where now
    // does (da-jix52): `1040` is 10:40 on the entry's day, `-5` five minutes
    // before it. With no time-args the target is now; under `-r` no
    // time-args is no shift, and the entry stays where it is.
    let now = DatumTime::now().timestamp();
    let placed = args.relative || args.time != Default::default();
    let mut from_now = args.time_flags && !args.relative;
    #[cfg(feature = "test-util")]
    if from_now {
        crate::commands::reading::refuse_bare_clock(&args.time)?;
    }
    // da-bjxr6: a day alone, `-y` or `-d` with no clock and no `-D`, keeps
    // the entry's own clock (vividn, 2026-11-07: «retime -y would work to
    // move an entry to the same time, just a day in the past»): under `-r`
    // that many days from the entry's, otherwise the day it names from
    // today. A day `-t` names stays the whole day.
    let day_alone = !args.time.full_day
        && args.time.time_values().next().is_none()
        && args.time.quick == 0
        && (args.time.yesterday > 0 || args.time.date.is_some());
    if from_now && day_alone {
        let mut read = args.time.clone();
        if read.timezone.is_none() {
            read.timezone = lived_zone(db, &read, now)?;
        }
        let day = build_time_from_flags(&read, now)?.civil().date();
        args.time.date = Some(datum_parse::time::ymd(day));
        args.time.yesterday = 0;
        from_now = false;
    }
    let shift = args.relative || day_alone;
    let anchored = placed && !from_now;
    if from_now && args.time.timezone.is_none() {
        args.time.timezone = lived_zone(db, &args.time, now)?;
    }
    // `+5`, `-y -t +5`, `-z` alone, anything under `-r`: no clock time is
    // stated, so how well the entry's time is known stays as it was.
    let shifted = args.relative
        || anchored && (args.time.time.as_deref()).is_none_or(|t| t.starts_with(['+', '-']));
    let build = |time: &datum_parse::input::TimeArgs, own: &DatumTime| match anchored {
        true => build_time_anchored(time, own.timestamp(), Some(own), shift),
        false => build_time_anchored(time, now, None, false),
    };
    // da-z3fzv: a wall time a fall-back night repeats is asked about as a
    // log's is (da-6i7l1), before the write, of the first entry the args
    // make it of; the answer is every entry's. The args are those built
    // above: a from-now day alone is its date by now, which names no clock
    // and so asks nothing.
    if placed {
        let read = |own: &DatumTime, later| {
            let time = datum_parse::input::TimeArgs {
                later,
                ..args.time.clone()
            };
            build(&time, own).ok()
        };
        let targets = db.retime_targets(&filters)?;
        let asked = targets.iter().filter_map(|e| e.at.as_ref()).find(|own| {
            matches!((read(own, false), read(own, true)), (Some(a), Some(b)) if a.utc() != b.utc())
        });
        if let Some(own) = asked {
            match which_reading(|later| read(own, later), "-t ")? {
                Some(later) => args.time.later = later,
                None => {
                    println!("Aborted.");
                    return failures.finish();
                }
            }
        }
    }
    let place = |own: &DatumTime| {
        let mut t = build(&args.time, own)
            .map_err(|e| datum_core::error::DatumError::Other(format!("{e:#}")))?;
        if shifted && t.uncertainty.is_none() {
            t.uncertainty.clone_from(&own.uncertainty);
        }
        Ok(t)
    };
    report(db, several, &filters, failures, &output, |f| {
        db.set_start_time(f, zone_stated, place)
    })
}

/// The entry a filter of one names.
fn named<'a>(filter: &RetimeFilter<'a>) -> &'a str {
    filter.slug_or_hid.unwrap_or_default()
}

/// Move what `filters` select through `write`, and echo it.
/// da-bgq2: one RETIME echo per moved row — the shape every write has, its
/// moved time `old → new` (da-amc4h) — rather than a count and a raw offset.
/// A retime that matched nothing is an error, not a silent success: the
/// only ways to get here empty are a bulk filter that selected no rows and
/// a target that is timeless (never a retime target).
fn report(
    db: &Db,
    several: bool,
    filters: &[RetimeFilter],
    mut failures: Failures,
    output: &OutputArgs,
    write: impl Fn(&[RetimeFilter]) -> datum_core::error::Result<Vec<datum_core::db::Retimed>>,
) -> Result<()> {
    let moved = failures.write(
        filters,
        |f| named(f),
        |f| {
            let moved = unchanged(several, write(f).map_err(Into::into))?;
            anyhow::ensure!(!moved.is_empty(), "no entries retimed");
            Ok(moved)
        },
    )?;
    crate::cmd::stamp_batch(db);
    let registry = registry_of(db, moved.iter().map(|r| &r.entry));
    for r in &moved {
        show_retime(&r.before, &r.entry, registry.as_ref(), output);
    }
    failures.finish()
}

/// `-r/--relative` shifts the entry's own time, so an absolute clock or
/// date form has no meaning under it and is refused up front: the user
/// gets a directive error instead of a surprise placement.
fn refuse_absolute(time: &datum_parse::input::TimeArgs) -> Result<()> {
    // A day `-t` names (`-t sunday`) is a date as `-d`'s is.
    let mut dates = Vec::new();
    for t in time.time_values() {
        let ta = parse_time(t, TimeCtx::now())?;
        if ta.absolute.is_some() || ta.iso_instant.is_some() || ta.iso_naive.is_some() {
            anyhow::bail!(
                "-r/--relative does not support absolute clock-time forms (-t HH:MM); \
                 use a numeric -t -N or stacked -q for relative shifts."
            );
        }
        dates.extend(ta.date);
    }
    if let Some(d) = &time.date {
        dates.push(parse_date(d, TimeCtx::now())?);
    }
    if dates.iter().any(|d| d.absolute.is_some()) {
        anyhow::bail!(
            "-r/--relative does not support absolute date forms (-d YYYY-MM-DD); \
             use a numeric -d ±N or stacked -y for relative day shifts."
        );
    }
    Ok(())
}
