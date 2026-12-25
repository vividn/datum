//! `stats` per closed day (da-n7tp2). vividn: «could there be some sort of
//! index that is kept that aggregates results without having to load the
//! entire history?». A window's whole closed days are read from the cache
//! — each one the rollup of that day alone, filled by ONE read of the
//! field's timeline cut at midnights — and only its partial edges and
//! today are computed live, by the code that computes an uncached window.
//!
//! It stays true by the triggers in `datum-core`'s `db/stats_cache.sql` —
//! every write leaves the first day it can have changed, which the next read
//! refills from — and a stamp: this module's [`VERSION`], the host zone the
//! zone timeline falls back to and the schema version. `-z` reads around it — its days are another zone's.
//! `datum check stats` recomputes cached days from the entries: a sample, then
//! the days around what was written since it last ran ([`check_sample`]).

use datum_core::db::{CachedDay, CachedState, Dirty, Refill};
use datum_core::migrations::CURRENT_SCHEMA_VERSION;
use datum_parse::time::{parse_utc, ymd, LocalTime, TimestampExt};

use crate::commands::render_helpers::utc_midnight;
use datum_parse::Dur;
use jiff::{SignedDuration, Timestamp};

use super::*;

/// Bump when a cached day would read differently: what a [`Tally`] holds,
/// how a span or a row is counted, or how days are cut.
const VERSION: u32 = 3;

/// The cache, ready to read for one run.
pub(super) struct Cache<'a> {
    db: &'a Db,
    /// Today in the database's zone: the first day never cached.
    today: Date,
    /// The database's zones, exact from a few days back to now.
    zones: ZoneTimeline,
    /// The first day each field's writes not accounted for reach (`None`:
    /// all of them), as of opening.
    dirty: BTreeMap<String, Option<Date>>,
    /// The first day a zone change reaches in every field, when one is
    /// not accounted for yet: folded into the next refill.
    zone: Option<Option<Date>>,
}

impl<'a> Cache<'a> {
    /// The cache for this run, or `None` when it reads around it: a
    /// read-only open computes every day live and stores none (da-uxfj3).
    pub(super) fn open(db: &'a Db, args: &StatsArgs) -> Result<Option<Self>> {
        if args.no_cache || args.time.timezone.is_some() || db.read_only() {
            return Ok(None);
        }
        Ok(Some(Cache::new(db)?))
    }

    /// Its zones are its own, read from a few days back to now: a window's
    /// stop after its end (da-l8240), and today and a recent write's day
    /// are read in the zone of now.
    fn new(db: &'a Db) -> Result<Self> {
        let now = DatumTime::now().timestamp();
        let zones = &db.zone_timeline(Zone::host(), Some(now - FOUR_DAYS))?;
        let today = local_date_at(zones, now);
        let (mut dirty, mut zone) = (BTreeMap::new(), None);
        for row in db.stats_cache_open(&stamp())? {
            let day = reach(zones, &row);
            let slot = match row.0.is_empty() {
                true => zone.get_or_insert(day),
                false => dirty.entry(row.0).or_insert(day),
            };
            *slot = earlier(*slot, day);
        }
        Ok(Cache {
            db,
            today,
            zones: zones.clone(),
            dirty,
            zone,
        })
    }

    /// The tally of `[start, end)`: the cached days wholly inside it, and
    /// the stretches before and after them computed live. `None` when no
    /// closed day lies wholly inside it.
    pub(super) fn tally(
        &self,
        field: &str,
        start: Option<Timestamp>,
        end: Timestamp,
        zones: &ZoneTimeline,
    ) -> Result<Option<Tally>> {
        let first = first_day(start, zones)?;
        // Today's midnight in the cache's zones: a past window's stop
        // short of now (da-l8240).
        let last = local_date_at(zones, end.min(midnight(&self.zones, self.today)));
        if first.is_some_and(|f| f >= last) {
            return Ok(None);
        }
        self.fill(field, first)?;
        let (lo, hi) = (first.map(|d| midnight(zones, d)), midnight(zones, last));

        let mut tally = Tally::default();
        if let (Some(s), Some(lo)) = (start, lo) {
            if s < lo {
                tally.add(&load_timeline(field, self.db, start, lo)?, start, lo);
            }
        }
        let (states, span) =
            self.db
                .stats_cache_sum(field, first.map(ymd).as_deref(), &ymd(last))?;
        for s in states {
            if s.seconds > 0 {
                *tally.dur.entry(s.state.clone()).or_default() += s.seconds;
            }
            if s.count > 0 {
                *tally.count.entry(s.state.clone()).or_default() += s.count;
            }
            for (bit, class) in CLASSES {
                if s.class & bit != 0 {
                    note_class(&mut tally.class, &s.state, class);
                }
            }
        }
        if let Some((first, last)) = span {
            tally.earliest.get_or_insert(parse(&first)?);
            tally.latest = Some(parse(&last)?);
        }
        if hi < end {
            tally.add(
                &load_timeline(field, self.db, Some(hi), end)?,
                Some(hi),
                end,
            );
        }
        // A day is cached with its own readings only: the window's reading
        // of the labels outside it is today's, as it is uncached.
        let outside = seen_outside(self.db, &timeline_params(field, start, end))?;
        for (state, class, _) in outside {
            note_class(&mut tally.class, &state, class);
        }
        Ok(Some(tally))
    }

    /// Cache `field`'s days from `want` (`None`: its first) up to today: one
    /// read of its timeline, cut at each midnight. Writes nothing when those
    /// days are cached and no write reached them: a write today leaves the
    /// cache as it is.
    fn fill(&self, field: &str, want: Option<Date>) -> Result<()> {
        let held = self.db.stats_cache_through(field)?;
        let reached = self.dirty.get(field).copied().into_iter().chain(self.zone);
        if plan(held, reached, want, self.today).is_none() {
            return Ok(());
        }
        self.db
            .stats_cache_fill(field, &stamp(), |held, dirty| -> Result<Option<Refill>> {
                let reached = dirty.iter().map(|row| reach(&self.zones, row));
                // Every field's: a zone change this refill accounts for.
                let zone = (dirty.iter().filter(|row| row.0.is_empty()))
                    .map(|row| reach(&self.zones, row))
                    .reduce(earlier);
                let Some((from, lo)) = plan(held, reached, want, self.today) else {
                    return Ok(None);
                };
                let since = from.map(|d| utc_midnight(d).plus(-FOUR_DAYS));
                let zones = self.db.zone_timeline(Zone::host(), since)?;
                let until = midnight(&zones, self.today);
                let timeline =
                    load_timeline(field, self.db, from.map(|d| midnight(&zones, d)), until)?;
                let begins = (timeline.spans.first().map(|s| s.from))
                    .into_iter()
                    .chain(timeline.rows.first().map(|r| r.occur))
                    .min();
                // A field with no closed day has nothing to cache: `stats
                // typo`, or a field logged today for the first time, keeps no watermark.
                let Some(first) = from.or(begins.map(|t| local_date_at(&zones, t))) else {
                    return Ok(None);
                };
                let dates: Vec<Date> = first
                    .series(1.day())
                    .take_while(|d| *d < self.today)
                    .collect();
                if dates.is_empty() {
                    return Ok(None);
                }
                let edges: Vec<Timestamp> = (dates.iter().chain([&self.today]))
                    .map(|d| midnight(&zones, *d))
                    .collect();
                let days = (dates.iter().zip(cut(&timeline, &edges)))
                    .map(|(d, t)| cached_day(ymd(*d), t))
                    .collect();
                let day = |d: Option<Date>| d.map(ymd);
                Ok(Some(Refill {
                    zone: zone.map(|d| day(d).unwrap_or_default()),
                    // Replacing from `lo` itself is the whole field anew.
                    from: day(from).filter(|_| from != lo),
                    days,
                    lo: day(lo).unwrap_or_default(),
                    through: ymd(self.today),
                }))
            })
    }
}

/// How far before a day its zones are read from.
const FOUR_DAYS: SignedDuration = SignedDuration::from_hours(4 * 24);

/// The date a UTC clock reads at `t`.
fn utc_date(t: Timestamp) -> Date {
    jiff::tz::Offset::UTC.to_datetime(t).date()
}

/// The first whole day at or after `start` (`None`: the field's first).
fn first_day(start: Option<Timestamp>, zones: &ZoneTimeline) -> Result<Option<Date>> {
    let Some(start) = start else {
        return Ok(None);
    };
    let d = local_date_at(zones, start);
    Ok(Some(match midnight(zones, d) < start {
        true => add_days(d, 1),
        false => d,
    }))
}

/// The refill that makes `[want, today)` cached, given the days `held` —
/// `(lo, day)` — and the first days writes `reached` since: `(from, lo)`,
/// read from `from` and cached from `lo` on (`None`: the field's first), or
/// `None` when they are cached already. A cache that reaches back far
/// enough is topped up from where it stops; one that does not is read anew
/// from `want`.
fn plan(
    held: Option<(String, String)>,
    reached: impl Iterator<Item = Option<Date>>,
    want: Option<Date>,
    today: Date,
) -> Option<(Option<Date>, Option<Date>)> {
    let anew = Some((want, want));
    let Some((lo, day)) = held else {
        return anew;
    };
    let read = |d: &str| Date::strptime("%Y-%m-%d", d).ok();
    let lo = read(&lo);
    // A write that reached the field's first day leaves nothing cached.
    let Some(hi) = reached.fold(read(&day), earlier) else {
        return anew;
    };
    let reaches = lo.is_none_or(|lo| want.is_some_and(|w| lo <= w));
    match lo.is_none_or(|lo| hi > lo) && reaches {
        true if hi >= today => None,
        true => Some((Some(hi), lo)),
        false => anew,
    }
}

/// The earlier of two first days, where `None` is the field's first.
fn earlier(a: Option<Date>, b: Option<Date>) -> Option<Date> {
    a.zip(b).map(|(a, b)| a.min(b))
}

/// The first day a write not accounted for can have changed: a zone
/// change's (field `''`), in any field, is two days before its UTC date — a
/// local midnight is never further — and a field's own is [`dirty_day`].
fn reach(zones: &ZoneTimeline, (field, dur, at): &Dirty) -> Option<Date> {
    match field.is_empty() {
        true => Some(add_days(utc_date(parse_utc(at).ok()?), -2)),
        false => dirty_day(zones, dur, at),
    }
}

/// The first day a write of `at` and `dur` can have changed: its leading
/// edge's, in the database's zone — a block resumes the state before it, so
/// everything after, not only up to the next change. `None`, the field's
/// first, for a spec of the field (`at` is `''`) or a duration past the
/// calendar.
///
/// Exact for a recent write, in `zones` — a write today must not refill
/// yesterday. An older one takes the day before its UTC date, which no zone
/// is further from, rather than read the zone history from it to now.
/// `zones` is today's timeline, so a zone change inside the exact window
/// would cut a recent day by the new zone; the zone change's own row
/// ([`reach`], two days back) covers that day, which holds only while this
/// window is no wider than that margin.
fn dirty_day(zones: &ZoneTimeline, dur: &str, at: &str) -> Option<Date> {
    let at = parse_utc(at).ok()?;
    let secs = Dur::parse(dur).and_then(|d| d.as_seconds()).unwrap_or(0);
    // Whole days may be a full day's, counted by a calendar the mark says no
    // zone of: a day more covers it.
    let more = i64::from(secs > 0 && secs % 86_400 == 0);
    let edge = at
        .checked_sub(SignedDuration::from_secs(
            secs.saturating_add(86_400 * more),
        ))
        .ok()?;
    match edge >= DatumTime::now().timestamp() - SignedDuration::from_hours(48) {
        true => Some(local_date_at(zones, edge)),
        false => utc_date(edge).yesterday().ok(),
    }
}

/// What a cache must carry to be this datum's.
fn stamp() -> String {
    format!("{VERSION} {} {CURRENT_SCHEMA_VERSION}", Zone::host().name())
}

/// How many cached days `datum check stats` recomputes.
const SAMPLE: usize = 32;

/// `datum check stats`: recompute cached days from the entries, each over
/// that day alone: how many it recomputed, and every `(field, day)` whose
/// cached reading differs. With `fix`, a differing day and those after it
/// are dropped from the cache, so the next `stats` fills them again.
///
/// Which days (da-6jzmr): `again`, `(field, day)`, on every run; and with
/// no `changed`, a run from scratch, a random sample, otherwise the days
/// around each row `changed` since, `(hid, field, at)`. A write the cache
/// missed changes its own leading edge's day, which this reads, though a
/// state's write reaches every day after it too: `fix` drops the day found
/// and every one after it.
pub fn check_sample(
    db: &Db,
    fix: bool,
    again: Vec<(String, String)>,
    changed: Option<&[(String, String, String)]>,
) -> Result<(usize, Vec<(String, String)>)> {
    let mut sample: BTreeSet<_> = match changed {
        None => db.stats_cache_sample(SAMPLE)?.into_iter().collect(),
        Some(changed) => match near(db, changed)? {
            Some(days) => days,
            None => db.stats_cache_sample(SAMPLE)?.into_iter().collect(),
        },
    };
    sample.extend(again);
    let recomputed = sample.len();
    if recomputed == 0 {
        return Ok((0, Vec::new()));
    }
    let cache = Cache::new(db)?;
    let mut differ = Vec::new();
    for (field, day) in sample {
        let date = Date::strptime("%Y-%m-%d", &day).context("stats cache: bad day")?;
        // A day a write has reached since is filled again first.
        cache.fill(&field, Some(date))?;
        let next = add_days(date, 1);
        // The day's zones, to three days after it: not on to now (da-l8240).
        let since = utc_midnight(date).plus(-FOUR_DAYS);
        let until = utc_midnight(next).plus(SignedDuration::from_hours(72));
        let zones = db.zone_timeline_between(Zone::host(), Some(since), Some(until))?;
        let edges = [midnight(&zones, date), midnight(&zones, next)];
        let timeline = load_timeline(&field, db, Some(edges[0]), edges[1])?;
        let fresh = cut(&timeline, &edges)
            .pop()
            .map(|t| cached_day(day.clone(), t));
        let (states, span) = db.stats_cache_sum(&field, Some(&day), &ymd(next))?;
        if fresh
            != Some(CachedDay {
                day: day.clone(),
                states,
                span,
            })
        {
            if fix {
                db.stats_cache_forget(&field, &day)?;
            }
            differ.push((field, day));
        }
    }
    differ.sort();
    Ok((recomputed, differ))
}

/// The cached days a write of `changed` can have reached, as the triggers
/// mark it ([`dirty_day`]): its field's from the day of its leading edge to
/// the day after it, each UTC date widened by a day, as no local day is
/// further. A fault in that marking shows first at the leading edge, so
/// those days come first: at most [`SAMPLE`], spread evenly over the edges
/// where they alone are more, so a run reading a big change costs what one
/// from scratch does. `None`, read from scratch, where a row is gone and
/// its duration with it.
fn near(
    db: &Db,
    changed: &[(String, String, String)],
) -> Result<Option<BTreeSet<(String, String)>>> {
    let hids: Vec<String> = (changed.iter())
        .filter(|(.., at)| !at.is_empty())
        .map(|(hid, ..)| hid.clone())
        .collect();
    let durs: BTreeMap<String, SignedDuration> = (db.entries_of(&hids)?.into_iter())
        .map(|e| (e.hid.to_string(), e.elapsed()))
        .collect();
    let (mut edges, mut rest) = (BTreeSet::new(), BTreeSet::new());
    for (hid, field, at) in changed {
        let Ok(at) = parse_utc(at) else {
            continue;
        };
        let Some(dur) = durs.get(hid) else {
            return Ok(None);
        };
        // A duration past the calendar reaches the field's first day.
        let edge = at.checked_sub((*dur).max(SignedDuration::ZERO));
        let edge = edge.map_or(Date::MIN, utc_date);
        let day = |d, by| ymd(add_days(d, by));
        let edge_to = day(edge, 1);
        for d in db.stats_cache_days(field, &day(edge, -1), &day(utc_date(at), 1))? {
            match d <= edge_to {
                true => edges.insert((field.clone(), d)),
                false => rest.insert((field.clone(), d)),
            };
        }
    }
    let step = edges.len().div_ceil(SAMPLE).max(1);
    let mut days: BTreeSet<_> = edges.into_iter().step_by(step).collect();
    let left = SAMPLE.saturating_sub(days.len());
    days.extend(
        rest.into_iter()
            .filter(|d| !days.contains(d))
            .take(left)
            .collect::<Vec<_>>(),
    );
    Ok(Some(days))
}

/// A class and the bit the cache stores it as.
const CLASSES: [(u8, StateClass); 3] = [
    (1, StateClass::Tracked),
    (2, StateClass::Closed),
    (4, StateClass::Untracked),
];

fn parse(t: &str) -> Result<LocalTime> {
    LocalTime::parse(t, true).with_context(|| format!("stats cache: bad instant {t}"))
}

/// The timeline's tally of each day `[edges[i], edges[i + 1])`, as
/// [`Tally::add`] would add that day alone, in one pass: a span is cut at
/// the midnights it crosses, a row falls in its own day.
fn cut(timeline: &Timeline, edges: &[Timestamp]) -> Vec<Tally> {
    let n = edges.len() - 1;
    let mut days: Vec<Tally> = (0..n).map(|_| Tally::default()).collect();
    let day_of = |t: Timestamp| edges.partition_point(|m| *m <= t).checked_sub(1);
    let now = DatumTime::now().timestamp();
    for (i, span) in timeline.spans.iter().enumerate() {
        let Some(state) = &span.state else { continue };
        let to = timeline.spans.get(i + 1).map_or(now, |next| next.from);
        let mut k = day_of(span.from).unwrap_or(0);
        // At least the day the span starts in, as `Tally::add` notes every
        // span's class; then each day it overlaps. A span starting in the
        // future has `to` (now) before `from`.
        while k < n && edges[k] < to.max(span.from.plus(TICK)) {
            let day = &mut days[k];
            add_overlap(
                &mut day.dur,
                state,
                span.from,
                to,
                Some(edges[k]),
                edges[k + 1],
            );
            note_class(&mut day.class, state, span.class);
            k += 1;
        }
    }
    for row in &timeline.rows {
        let Some(day) = day_of(row.occur).and_then(|k| days.get_mut(k)) else {
            continue;
        };
        note_class(&mut day.class, &row.state, row.class);
        *day.count.entry(row.state.clone()).or_default() += 1;
        day.earliest.get_or_insert(row.local);
        day.latest = Some(row.local);
    }
    days
}

fn cached_day(day: String, t: Tally) -> CachedDay {
    let states = (t.class.iter())
        .map(|(state, class)| CachedState {
            state: state.clone(),
            count: t.count.get(state).copied().unwrap_or(0),
            seconds: t.dur.get(state).copied().unwrap_or(0),
            class: CLASSES
                .iter()
                .find(|(_, c)| c == class)
                .map_or(0, |(b, _)| *b),
        })
        .collect();
    let span = t.earliest.zip(t.latest);
    CachedDay {
        day,
        states,
        span: span.map(|(a, b)| (a.to_rfc3339(), b.to_rfc3339())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_tops_up_what_reaches_back_and_reads_anew_what_does_not() {
        let d = |s: &str| s.parse::<Date>().ok();
        let held = |lo: &str, day: &str| Some((lo.to_string(), day.to_string()));
        let today = d("2026-06-15").unwrap();
        let plan =
            |held, reached: Vec<Option<Date>>, want| plan(held, reached.into_iter(), want, today);
        let june = d("2026-06-01");
        // Nothing cached yet: read from what is wanted.
        assert_eq!(plan(None, vec![], june), Some((june, june)));
        // Cached through today, and a write today: nothing to do.
        assert_eq!(
            plan(held("", "2026-06-15"), vec![d("2026-06-15")], None),
            None
        );
        // A write on the 10th: top up from it, keeping the first day.
        let tenth = d("2026-06-10");
        assert_eq!(
            plan(held("", "2026-06-15"), vec![tenth], None),
            Some((tenth, None))
        );
        // A spec of the field reaches its first day: anew.
        assert_eq!(
            plan(held("", "2026-06-15"), vec![None], june),
            Some((june, june))
        );
        // Cached from the 5th, wanted from the 1st: anew from the 1st.
        assert_eq!(
            plan(held("2026-06-05", "2026-06-15"), vec![], june),
            Some((june, june))
        );
        // Cached from the 5th, but a write lowered its end below that: anew.
        let fifth = d("2026-06-05");
        assert_eq!(
            plan(held("2026-06-05", "2026-06-03"), vec![], fifth),
            Some((fifth, fifth))
        );
    }

    #[test]
    fn a_duration_past_the_calendar_reaches_the_fields_first_day() {
        let zones = ZoneTimeline::single(Zone::host());
        // Long past, so the write takes the day before its UTC date, whatever the clock.
        let at = "2000-06-15T12:00:00Z";
        assert_eq!(dirty_day(&zones, "PT2600000000H", at), None);
        assert_eq!(
            dirty_day(&zones, "PT2H", at),
            "2000-06-14".parse::<Date>().ok()
        );
    }

    /// A day before year 0 is keyed as it was before jiff, and read back.
    #[test]
    fn a_day_before_year_0_is_keyed_as_stored() {
        let db = Db::open_in_memory().unwrap();
        let at = "-0044-03-15T12:00:00Z"
            .parse::<datum_parse::time::Instant>()
            .unwrap();
        let e = datum_core::entry::Entry::new_legacy(
            "ides",
            datum_core::verb::Verb::Point,
            None,
            None,
            Some(DatumTime::from_stored(at, 0, Some("UTC"))),
            None,
            "d1",
        );
        db.insert_entry(&e).unwrap();
        let mut cache = Cache::new(&db).unwrap();
        cache.today = jiff::civil::date(-44, 3, 17);
        cache.fill("ides", None).unwrap();
        let days = db.stats_cache_days("ides", "-", "0").unwrap();
        assert_eq!(days, ["-0044-03-15", "-0044-03-16"]);
        let held = db.stats_cache_through("ides").unwrap();
        assert_eq!(plan(held, [].into_iter(), None, cache.today), None);
    }
}
