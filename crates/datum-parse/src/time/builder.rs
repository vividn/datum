//! `TimeBuilder` — compose stacked flags into a final `DatumTime`.

use chrono::{DateTime, FixedOffset};
use jiff::civil::{self, date};
use jiff::{SignedDuration, Timestamp};

use crate::error::{ParseError, Result};
use crate::time::chrono_compat::{civil, timestamp, utc};
use crate::time::context::TimeCtx;
use crate::time::date::{add_days, ymd, DateArg};
use crate::time::datum_time::DatumTime;
use crate::time::dur::quick_uncertainty_for_count;
use crate::time::resolve::{Resolved, Zone};
use crate::time::time::TimeArg;
use crate::time::uncertainty::UncertaintyUnit;
use crate::time::uncertainty::{Direction, Uncertainty};

/// Whether a time may be on `day`: [`TimeBuilder::in_range`] says why.
pub(super) fn in_calendar(day: civil::Date) -> bool {
    (date(-9999, 1, 3)..=date(9999, 12, 29)).contains(&day)
}

pub(super) fn outside_calendar(time: impl std::fmt::Display) -> ParseError {
    ParseError::InvalidTime(format!(
        "{time} is outside the calendar, -9999-01-03 to 9999-12-29"
    ))
}

/// Build a `DatumTime` from the combination of -y stacks, -q stacks,
/// -d arg, -t arg, and an optional base time (defaults to now).
#[derive(Default)]
pub struct TimeBuilder {
    pub days_back: i64,
    /// A `-d` or `-y` was given, whatever it adds up to: `-d today` moves
    /// nothing and still names a day.
    pub day_named: bool,
    pub minutes_back: i64,
    /// Signed relative shift from `-t ±N` (positive = future). Held as a
    /// `Duration` rather than folded into `minutes_back` so decimal and
    /// unit offsets (`-3.5`, `+10m`, `-1.5h`) keep second precision.
    pub time_offset: SignedDuration,
    pub date_override: Option<civil::Date>,
    pub time_override: Option<civil::Time>,
    /// ISO-8601 datetime with explicit zone (`...Z` / `...+02:00`) — a
    /// fully-resolved instant. Replaces "now" as the build base, and its
    /// offset is the entry's zone unless `self.timezone` (`-z`) names one.
    pub iso_instant_override: Option<DateTime<FixedOffset>>,
    /// ISO-8601 datetime without zone suffix (`2024-03-16T15:30:00`).
    /// Interpreted as local-in-the-effective-zone (`self.timezone` or
    /// host local) when [`build`](Self::build) resolves it.
    pub iso_naive_override: Option<civil::DateTime>,
    /// Implicit uncertainty produced by `-q*` stacks (None when no `-q`
    /// given). Overridden by any explicit `±N` attached to a `-d`/`-t` arg.
    pub quick_uncertainty: Option<Uncertainty>,
    /// Explicit `±N` supplied via `-d` or `-t`. Beats `quick_uncertainty`.
    pub explicit_uncertainty: Option<Uncertainty>,
    /// Pre-validated zone name from `-z/--timezone`. When `Some`, `build()`
    /// anchors all date/time math in this zone instead of `Local`. Callers
    /// must resolve it via [`crate::time::resolve_timezone`] first.
    pub timezone: Option<String>,
    /// Direction hint for the time portion (trailing `+`/`-` on `-t`).
    /// Only consumed when `time_override` is the resolution path —
    /// pinned ISO inputs and relative `±N` offsets ignore it.
    pub time_direction: Option<Direction>,
    /// `-D/--full-day`: collapse the entry to a date-only event. When true
    /// (or when a date is supplied without any time/quick input),
    /// `build_with_uncertainty` strips the time-of-day to 00:00:00 in the
    /// effective zone and emits a `P1D` uncertainty.
    pub full_day: bool,
    /// A wall reading a fall-back night repeats is read as its later
    /// instant, not its earlier (da-6i7l1): the answer to the question
    /// datum asks of a typed time that names both.
    pub later: bool,
}

#[cfg(feature = "native")]
impl TimeBuilder {
    /// Construct a builder anchored at "now" in the local timezone. Requires
    /// the `native` feature; callers targeting WASM should build via
    /// [`TimeBuilder::build_at`] with an explicit instant.
    pub fn now() -> Self {
        Self::default()
    }
}

impl TimeBuilder {
    pub fn with_yesterday_count(mut self, n: i64) -> Self {
        self.days_back += n;
        self.day_named |= n != 0;
        self
    }

    pub fn with_quick_count(mut self, n: i64) -> Self {
        // `-q` scales the time offset (5 min per flag). Uncertainty is set
        // separately by `with_quick_uncertainty` so callers that only want the
        // offset can opt out.
        self.minutes_back += n * 5;
        self
    }

    /// Apply the `-q*` scaling rule (see `quick_uncertainty_for_count`).
    /// A zero count leaves the uncertainty unchanged.
    pub fn with_quick_uncertainty(mut self, n: u32) -> Self {
        if n == 0 {
            return self;
        }
        self.quick_uncertainty = Some(quick_uncertainty_for_count(n));
        self
    }

    pub fn with_date_arg(mut self, arg: DateArg) -> Self {
        self.day_named = true;
        if let Some(abs) = arg.absolute {
            // A date replaces the day named so far; a later `-y` or
            // relative `-d` counts back from it.
            self.date_override = Some(abs);
            self.days_back = 0;
        } else {
            self.days_back += -arg.days_offset; // -1 means yesterday → days_back += 1
        }
        if let Some(u) = arg.uncertainty {
            self.explicit_uncertainty = Some(u);
        }
        self
    }

    pub fn with_time_arg(mut self, arg: TimeArg) -> Self {
        // `-t sunday` / `-t 2024-03-16`: the value named a day, not a
        // clock, so it takes the date path and lands as a date-only event.
        if let Some(date) = arg.date {
            return self.with_date_arg(date);
        }
        if let Some(instant) = arg.iso_instant {
            self.iso_instant_override = Some(instant);
        } else if let Some(naive) = arg.iso_naive {
            self.iso_naive_override = Some(naive);
        } else if let Some(abs) = arg.absolute {
            self.time_override = Some(abs);
            // Direction is only meaningful when we resolve a bare clock
            // against "today" — that's the time_override path.
            self.time_direction = arg.direction;
        } else if let Some(offset) = arg.offset {
            // Signed relative shift (`+5` future, `-8` past, `-3.5`/`-10m`
            // sub-minute). Stored as a Duration so decimal/unit offsets keep
            // their second-precision instead of truncating to whole minutes.
            self.time_offset += offset;
        }
        if let Some(u) = arg.uncertainty {
            self.explicit_uncertainty = Some(u);
        }
        self
    }

    /// Refuse a `-q` or a `-t ±N` beside a named day with no clock
    /// (da-e93nr): shift then day and day then shift part at midnight and
    /// at a DST change, so where the anchor is now neither is picked.
    /// The day is asked as given, `-d today` names one; the shift is `-q`
    /// and, apart from it, what the `-t ±N` add up to, so `-t -6 -t +6`
    /// is no shift and `-q -t +5` is one.
    pub fn shift_needs_clock(self) -> Result<Self> {
        let clock = self.time_override.is_some()
            || self.iso_instant_override.is_some()
            || self.iso_naive_override.is_some();
        let shift = self.minutes_back != 0 || !self.time_offset.is_zero();
        if self.day_named && shift && !clock {
            return Err(ParseError::InvalidTime(
                "a relative time (-q, -t ±N) needs a clock when the day moves: give one, \
                 `-y -t 18:24`, or `-d 2026-10-05 -t 18:30 -t -6`"
                    .to_string(),
            ));
        }
        Ok(self)
    }

    /// Refuse a time on a day jiff's [`Timestamp`] (-9999-01-02T01:59:59Z to
    /// 9999-12-30T22:00Z) does not hold whole in every IANA zone, which would be
    /// stored as its edge. `ctx` is the clock the shifts move.
    pub fn in_range(self, ctx: TimeCtx) -> Result<Self> {
        let from = (self.iso_instant_override.as_ref().map(civil))
            .or(self.iso_naive_override)
            .or(ctx.reference)
            .unwrap_or_default();
        let shifted = from.saturating_add(self.elapsed()).date();
        let day = add_days(self.date_override.unwrap_or(shifted), -self.days_back);
        // A shift past the end leaves no clock, though `-d` names the day.
        let shifted = (!self.elapsed().is_zero()).then_some(shifted);
        match [Some(day), shifted]
            .into_iter()
            .flatten()
            .find(|d| !in_calendar(*d))
        {
            None => Ok(self),
            Some(day) => Err(outside_calendar(ymd(day))),
        }
    }

    /// What `-t ±N` and `-q` shift the instant by.
    fn elapsed(&self) -> SignedDuration {
        self.time_offset
            .saturating_sub(SignedDuration::from_mins(self.minutes_back))
    }

    /// Collapse the entry to a date-only event. Mirrors `-D/--full-day` on
    /// the CLI. Stays inert until `build_with_uncertainty` reads it.
    pub fn with_full_day(mut self, full_day: bool) -> Self {
        self.full_day = full_day;
        self
    }

    /// Anchor all date/time math in a specific zone. The string must
    /// already be one [`Zone::named`] reads (`America/New_York`, `UTC`,
    /// `UTC+5:30`, …); resolve it via [`crate::time::resolve_timezone`] at
    /// the call site first.
    /// Passing `None` keeps the default `Local` behavior.
    pub fn with_timezone(mut self, tz: Option<String>) -> Self {
        self.timezone = tz;
        self
    }

    /// Effective uncertainty — explicit `±` beats the implicit `-q` value.
    /// Returns `Uncertainty::exact()` when neither is set.
    pub fn uncertainty(&self) -> Uncertainty {
        self.explicit_uncertainty
            .clone()
            .or_else(|| self.quick_uncertainty.clone())
            .unwrap_or_else(Uncertainty::exact)
    }

    /// Build the `DatumTime` with its effective uncertainty already on it.
    /// Most callers route through this rather than [`build`] so the
    /// uncertainty travels with the time it belongs to (da-b8rs) instead of
    /// riding alongside in a second variable.
    ///
    /// When the input describes a date-only event (`full_day` set, or a
    /// date/`-y` with no time/quick input), the uncertainty is `P1D` and the
    /// time-of-day is stripped to 00:00:00 in the effective zone — mirroring
    /// datum's `toDatumTime(_, true)`.
    ///
    /// [`build`]: Self::build
    #[cfg(feature = "native")]
    pub fn build_with_uncertainty(self) -> DatumTime {
        self.build_with_uncertainty_now(crate::time::clock::now().timestamp())
    }

    /// [`build_with_uncertainty`] against an explicit wall clock, in the
    /// host's (or `-z`'s) zone. da-mjwq: two relative times on one line
    /// (`start_time=-20 end_time=-5`) must share one reading of the clock,
    /// or the span between them comes out a few milliseconds short and
    /// truncates to 14m59s.
    ///
    /// [`build_with_uncertainty`]: Self::build_with_uncertainty
    #[cfg(feature = "native")]
    pub fn build_with_uncertainty_now(self, now: Timestamp) -> DatumTime {
        let (zone, name) = self.host_zone();
        self.build_with_uncertainty_at(now, zone, name)
    }

    /// [`build_with_uncertainty`] against an explicit anchor.
    ///
    /// The two things the native path reads from the host — the wall clock
    /// and the effective zone — arrive as arguments here, so the whole
    /// composition runs on `wasm32-unknown-unknown` where neither exists.
    /// The native entry point delegates to it (da-7scm).
    ///
    /// [`build_with_uncertainty`]: Self::build_with_uncertainty
    pub fn build_with_uncertainty_at(
        self,
        now: Timestamp,
        zone: Zone,
        timezone_name: Option<String>,
    ) -> DatumTime {
        let only_date = self.is_only_date();
        let base = self.uncertainty();
        let uncertainty = if only_date {
            Uncertainty {
                seconds: 86_400,
                unit: UncertaintyUnit::Date,
            }
        } else {
            base
        };
        let dt = self.build_at(now, zone, timezone_name);
        let mut dt = if only_date {
            strip_to_start_of_day(dt)
        } else {
            dt
        };
        dt.uncertainty = uncertainty.to_iso();
        dt
    }

    /// True when the inputs describe a date-only event: explicit `full_day`,
    /// or a date/`-y` with no time-of-day input. A `-t` that named a day
    /// (`-t sunday`) is a date.
    pub fn is_only_date(&self) -> bool {
        let time_or_quick = self.time_override.is_some()
            || self.iso_instant_override.is_some()
            || self.iso_naive_override.is_some()
            || self.minutes_back != 0
            || !self.time_offset.is_zero()
            || self.quick_uncertainty.is_some();
        self.full_day || (self.day_named && !time_or_quick)
    }

    #[cfg(feature = "native")]
    pub fn build(self) -> DatumTime {
        self.build_now(crate::time::clock::now().timestamp())
    }

    /// [`build`](Self::build) against an explicit wall clock, in the host's
    /// (or `-z`'s) zone: the sides of one line share one reading of it.
    #[cfg(feature = "native")]
    pub fn build_now(self, now: Timestamp) -> DatumTime {
        let (zone, name) = self.host_zone();
        self.build_at(now, zone, name)
    }

    /// The effective zone for a native build: `-z` when supplied, else the
    /// host's.
    ///
    /// Both paths end at one `Zone`: `-z` supplies a name, and the host
    /// zone is the name `DatumTime` records anyway. Resolving through a
    /// zone instead of reaching for `chrono::Local` collapses what were
    /// two generic instantiations into one body, so there is no second
    /// place for a DST policy to drift (da-ztae).
    #[cfg(feature = "native")]
    fn host_zone(&self) -> (Zone, Option<String>) {
        match self.timezone.as_deref() {
            // Panic-safe: resolve_timezone() already validated the name
            // before it got here. A bad name at this point means the caller
            // skipped validation — surface it loudly rather than silently
            // falling back to the host zone.
            Some(tz_name) => (
                Zone::named(tz_name)
                    .expect("TimeBuilder: timezone field must be a validated zone name"),
                Some(tz_name.to_string()),
            ),
            None => match crate::time::clock::host_iana_tz_name() {
                Some(name) => (
                    Zone::named(&name).expect("host zone name must be a valid IANA name"),
                    Some(name),
                ),
                // A host that cannot name its zone still reports the right
                // offset, and an offset with no name is precisely what
                // `DatumTime::timezone` documents `None` for. Requiring a
                // name here is what made an unnameable host record UTC —
                // wrong instant, not merely a wrong label (da-2pgd).
                None => (Zone::Fixed(crate::time::clock::host_offset()), None),
            },
        }
    }

    /// Compose the stacked flags into a `DatumTime` anchored at `now` in
    /// `zone`, in v2's order: `-t`, then `-q`, then `-d`, then `-y`. So a
    /// `-q` or a `-t ±N` shifts the clock `-t` named (da-y4xv4), a `-d`
    /// names the day whatever the shifts crossed, and a `-y` counts back
    /// from it.
    ///
    /// The clock and the day are a wall reading (`wall`), read as an
    /// instant once it is whole, so a reading a DST night skips or repeats
    /// on the way (today's 02:30, bound for another day) never reaches the
    /// result. That read is [`Zone::resolve`] under
    /// [`Resolved::for_boundary`]: one must always come out, the later of a
    /// repeated reading under [`later`](Self::later). The `.single()`
    /// guards this replaces silently discarded the entire `-d`/`-t`
    /// override whenever the wall clock landed on a DST seam (da-ztae).
    /// Flags that move nothing leave the instant alone, so the later
    /// reading of a fall-back overlap is not re-read as the earlier.
    pub fn build_at(self, now: Timestamp, zone: Zone, timezone_name: Option<String>) -> DatumTime {
        // `-t`'s own offset is the zone unless `-z` named one (da-kvosn): a
        // typed offset is believed, and stored as what it is, an offset, or
        // as UTC by name for `Z` / `+00:00`, as v2 stores it. An offset the
        // zone in use gives at that instant only says which instant, and the
        // zone is kept: datum.day's cursor dates each reading of a repeated
        // hour so (da-6i7l1), the second being `+00:00` in London.
        let (zone, timezone_name) = match self.iso_instant_override {
            Some(t)
                if self.timezone.is_none()
                    && zone.offset_at(timestamp(t.to_utc())) != *t.offset() =>
            {
                match t.offset().local_minus_utc() {
                    0 => (Zone::Iana(jiff::tz::TimeZone::UTC), Some("UTC".to_string())),
                    _ => (Zone::Fixed(*t.offset()), None),
                }
            }
            _ => (zone, timezone_name),
        };
        let mut at = self
            .iso_instant_override
            .map_or(now, |t| timestamp(t.to_utc()));
        let mut wall = self
            .iso_naive_override
            .unwrap_or_else(|| zone.local_naive(at));
        // The instant `wall` reads as: `at` itself until `wall` has moved.
        let read = |wall: civil::DateTime, at: Timestamp| {
            if wall == zone.local_naive(at) {
                at
            } else {
                match zone.resolve(wall) {
                    Resolved::Ambiguous { second, .. } if self.later => second,
                    r => r.for_boundary(),
                }
            }
        };

        if let Some(time) = self.time_override {
            let from = wall;
            wall = from.date().to_datetime(time);
            let day = SignedDuration::from_hours(24);
            match self.time_direction {
                Some(Direction::Future) if wall <= from => wall = wall.saturating_add(day),
                Some(Direction::Past) if wall >= from => wall = wall.saturating_sub(day),
                _ => {}
            }
        }

        // `-t ±N` and `-q` are elapsed time, so they shift the instant.
        let elapsed = self.elapsed();
        if !elapsed.is_zero() {
            at = (read(wall, at).saturating_add(elapsed)).expect("only a Span can fail to add");
            wall = zone.local_naive(at);
        }

        // `-d` and `-y` are calendar days: the same wall clock on that day,
        // not 24 h of elapsed time (da-yxc71).
        let day = add_days(self.date_override.unwrap_or(wall.date()), -self.days_back);
        let at = read(day.to_datetime(wall.time()), at);

        // A fixed offset is not a zone: the offset is all there is, and a
        // name beside it (`UTC+2`) would only say it twice (da-kvosn).
        DatumTime::from_stored(
            utc(at),
            zone.offset_at(at).local_minus_utc() / 60,
            timezone_name
                .as_deref()
                .filter(|_| matches!(zone, Zone::Iana(_))),
        )
    }
}

/// Rewind a built `DatumTime` to 00:00:00 of the same calendar day in its
/// own zone. Preserves the IANA name and takes the offset there, because
/// midnight may sit on the far side of a DST transition from the original
/// time.
///
/// Midnight is a *day boundary*, so [`Resolved::for_boundary`] is exactly
/// the policy wanted: a fall-back overlap takes the earlier instant and a
/// spring-forward gap clamps to the transition, which is what makes
/// consecutive days abut with no hole and no double-count. Zones that shift
/// across midnight exist (Chile, Cuba, Lord Howe), so the old `panic!` on
/// that branch was reachable.
fn strip_to_start_of_day(dt: DatumTime) -> DatumTime {
    // A `DatumTime` with no zone name still has its stored offset, which has
    // no transitions — `Zone::of` yields that, so midnight resolves either way.
    let zone = Zone::of(&dt)
        .expect("strip_to_start_of_day: DatumTime.timezone must be a validated IANA name");
    let midnight = zone.local_naive(dt.timestamp()).start_of_day();
    let at = zone.resolve(midnight).for_boundary();
    DatumTime::from_stored(
        utc(at),
        zone.offset_at(at).local_minus_utc() / 60,
        dt.timezone(),
    )
    .with_uncertainty(dt.uncertainty)
}

#[cfg(all(test, feature = "native"))]
mod tests {
    use super::*;
    use crate::time::date::DateArg;
    use crate::time::time::TimeArg;
    use chrono::{FixedOffset, Utc};
    use jiff::civil::time;

    /// The ISO form a date-only entry lands on `DatumTime::uncertainty`.
    fn p1d() -> Option<String> {
        Some("P1D".to_string())
    }

    /// da-2pgd: a host whose zone cannot be *named* still has an offset, and
    /// that offset must survive into the row. Before this, the nameless case
    /// resolved through `Zone::named("UTC")`, so the stored instant moved by
    /// the host's whole distance from Greenwich and the row then claimed UTC
    /// as though it had been told.
    #[test]
    fn a_nameless_zone_keeps_its_offset_and_claims_no_name() {
        let zone = Zone::Fixed(FixedOffset::east_opt(2 * 3600).unwrap());
        let dt = TimeBuilder::now().build_at(DatumTime::now().timestamp(), zone, None);
        assert_eq!(dt.timezone(), None);
        assert_eq!(dt.offset_minutes(), 120);
    }

    /// `with_full_day(true)` collapses the base instant to midnight in the
    /// configured zone and reports `P1D` uncertainty. No anchor is set so the
    /// builder falls through to "now" — the assertions only depend on the
    /// stripping, not on the wall clock at test time.
    #[test]
    fn full_day_strips_time_and_emits_p1d() {
        let b = TimeBuilder::now()
            .with_timezone(Some("America/Chicago".into()))
            .with_full_day(true);

        let dt = b.build_with_uncertainty();
        assert_eq!(dt.uncertainty, p1d());
        let local = Zone::named("America/Chicago")
            .unwrap()
            .local_naive(dt.timestamp());
        assert_eq!(local.time(), time(0, 0, 0, 0));
        assert_eq!(dt.timezone(), Some("America/Chicago"));
    }

    /// An absolute `-d` with no `-t`/`-q` is a date-only event.
    #[test]
    fn date_alone_strips_time_and_emits_p1d() {
        let b = TimeBuilder::now()
            .with_timezone(Some("America/Chicago".into()))
            .with_date_arg(DateArg {
                days_offset: 0,
                absolute: Some(date(2024, 3, 16)),
                uncertainty: None,
                direction: None,
            });
        let dt = b.build_with_uncertainty();
        assert_eq!(dt.uncertainty, p1d());
        let local = Zone::named("America/Chicago")
            .unwrap()
            .local_naive(dt.timestamp());
        assert_eq!(local.time(), time(0, 0, 0, 0));
        assert_eq!(local.date(), date(2024, 3, 16));
    }

    /// `-y` (yesterday) alone is also a date-only event. Uses an implicit
    /// "now" anchor so we assert only the stripping + uncertainty, not the
    /// resulting calendar date.
    #[test]
    fn yesterday_alone_strips_time_and_emits_p1d() {
        let b = TimeBuilder::now()
            .with_timezone(Some("America/Chicago".into()))
            .with_yesterday_count(1);

        let dt = b.build_with_uncertainty();
        assert_eq!(dt.uncertainty, p1d());
        let local = Zone::named("America/Chicago")
            .unwrap()
            .local_naive(dt.timestamp());
        assert_eq!(local.time(), time(0, 0, 0, 0));
    }

    /// `--full-day` overrides any explicit clock input — the time is still
    /// stripped and uncertainty is still `P1D`.
    #[test]
    fn full_day_wins_over_clock() {
        let b = TimeBuilder::now()
            .with_timezone(Some("America/Chicago".into()))
            .with_date_arg(DateArg {
                days_offset: 0,
                absolute: Some(date(2024, 3, 16)),
                uncertainty: None,
                direction: None,
            })
            .with_time_arg(TimeArg {
                absolute: Some(time(5, 0, 0, 0)),
                iso_instant: None,
                iso_naive: None,
                date: None,
                offset: None,
                uncertainty: None,
                direction: None,
            })
            .with_full_day(true);

        let dt = b.build_with_uncertainty();
        assert_eq!(dt.uncertainty, p1d());
        let local = Zone::named("America/Chicago")
            .unwrap()
            .local_naive(dt.timestamp());
        assert_eq!(local.time(), time(0, 0, 0, 0));
        assert_eq!(local.date(), date(2024, 3, 16));
    }

    /// A fall-back-hour ISO-naive wall clock (`01:30` exists twice on
    /// 2024-11-03 in America/New_York) resolves to the *earlier* instant
    /// (EDT, −04:00 → 05:30 UTC) rather than panicking. This is the DST
    /// contract that `build_in_tz` now shares between the explicit-`-z` and
    /// host-local paths.
    #[test]
    fn iso_naive_dst_overlap_picks_earlier_instant() {
        let b = TimeBuilder::now()
            .with_timezone(Some("America/New_York".into()))
            .with_time_arg(TimeArg {
                absolute: None,
                iso_instant: None,
                iso_naive: Some(date(2024, 11, 3).at(1, 30, 0, 0)),
                date: None,
                offset: None,
                uncertainty: None,
                direction: None,
            });
        let dt = b.build();
        // Earlier of the two 01:30s is EDT (−04:00) → 05:30 UTC.
        assert_eq!(dt.offset_minutes(), -240);
        assert_eq!(
            dt.utc(),
            "2024-11-03T05:30:00Z".parse::<DateTime<Utc>>().unwrap()
        );
        assert_eq!(dt.timezone(), Some("America/New_York"));
    }

    /// `later` reads the same repeated 01:30 as its second instant (EST,
    /// −05:00 → 06:30 UTC): the answer to the question a log asks
    /// (da-6i7l1), and the zone stays the zone.
    #[test]
    fn iso_naive_dst_overlap_later_picks_later_instant() {
        let b = TimeBuilder {
            later: true,
            ..TimeBuilder::now()
        }
        .with_timezone(Some("America/New_York".into()))
        .with_time_arg(TimeArg {
            absolute: None,
            iso_instant: None,
            iso_naive: Some(date(2024, 11, 3).at(1, 30, 0, 0)),
            date: None,
            offset: None,
            uncertainty: None,
            direction: None,
        });
        let dt = b.build();
        assert_eq!(dt.offset_minutes(), -300);
        assert_eq!(
            dt.utc(),
            "2024-11-03T06:30:00Z".parse::<DateTime<Utc>>().unwrap()
        );
        assert_eq!(dt.timezone(), Some("America/New_York"));
    }

    /// Same fall-back hour, but with no `-z` so the build runs the
    /// host-local (`chrono::Local`) arm. This is the regression that the
    /// explicit-`-z` test above cannot catch: `chrono::Local` orders the
    /// `LocalResult::Ambiguous` pair latest first, so the
    /// resolver must pick by UTC instant, not tuple position. The earlier
    /// instant is still EDT (−04:00 → 05:30 UTC). Before the unification this
    /// path panicked outright ("Ambiguous/non-existent local datetime").
    #[test]
    fn iso_naive_dst_overlap_local_arm_picks_earlier_instant() {
        let _tz = crate::time::clock::test_tz::TzGuard::set(Some("America/New_York"));
        let b = TimeBuilder::now().with_time_arg(TimeArg {
            absolute: None,
            iso_instant: None,
            iso_naive: Some(date(2024, 11, 3).at(1, 30, 0, 0)),
            date: None,
            offset: None,
            uncertainty: None,
            direction: None,
        });
        let dt = b.build();
        assert_eq!(dt.offset_minutes(), -240);
        assert_eq!(
            dt.utc(),
            "2024-11-03T05:30:00Z".parse::<DateTime<Utc>>().unwrap()
        );
        assert_eq!(dt.timezone(), Some("America/New_York"));
    }

    /// `-d` paired with `-t` is NOT a date-only event — the explicit time
    /// must be preserved and the uncertainty falls back to exact.
    #[test]
    fn date_plus_time_keeps_clock_and_exact_uncertainty() {
        let b = TimeBuilder::now()
            .with_timezone(Some("America/Chicago".into()))
            .with_date_arg(DateArg {
                days_offset: 0,
                absolute: Some(date(2024, 3, 16)),
                uncertainty: None,
                direction: None,
            })
            .with_time_arg(TimeArg {
                absolute: Some(time(14, 37, 0, 0)),
                iso_instant: None,
                iso_naive: None,
                date: None,
                offset: None,
                uncertainty: None,
                direction: None,
            });
        let dt = b.build_with_uncertainty();
        // Exact is rendered as absent: `None` on the field, NULL in the
        // column (see `Uncertainty::to_iso`).
        assert_eq!(dt.uncertainty, None);
        let local = Zone::named("America/Chicago")
            .unwrap()
            .local_naive(dt.timestamp());
        assert_eq!(local.time(), time(14, 37, 0, 0));
    }

    /// The bug `.single()` used to cause: when the requested wall clock
    /// lands in a spring-forward gap, the *entire* `-d`/`-t` override was
    /// silently discarded and the entry kept "now". Under the boundary
    /// policy it clamps to the transition instead — the user's date is
    /// honoured, and it is a movement of minutes, not of months (da-ztae).
    #[test]
    fn date_and_time_landing_in_a_dst_gap_is_no_longer_discarded() {
        // 2024-03-10 02:30 does not exist in Chicago; the clock jumps
        // 01:59:59 CST → 03:00:00 CDT.
        let b = TimeBuilder::now()
            .with_timezone(Some("America/Chicago".into()))
            .with_date_arg(DateArg {
                days_offset: 0,
                absolute: Some(date(2024, 3, 10)),
                uncertainty: None,
                direction: None,
            })
            .with_time_arg(TimeArg {
                date: None,
                absolute: Some(time(2, 30, 0, 0)),
                iso_instant: None,
                iso_naive: None,
                offset: None,
                uncertainty: None,
                direction: None,
            });
        let dt = b.build();
        assert_eq!(
            dt.utc(),
            "2024-03-10T08:00:00Z".parse::<DateTime<Utc>>().unwrap(),
            "clamped to the transition, not left at `now`"
        );
    }

    /// The other half: a wall clock the fall-back overlap repeats resolves
    /// to the earlier of the two instants rather than being dropped.
    #[test]
    fn date_and_time_in_a_dst_overlap_takes_the_earlier_instant() {
        let b = TimeBuilder::now()
            .with_timezone(Some("America/Chicago".into()))
            .with_date_arg(DateArg {
                days_offset: 0,
                absolute: Some(date(2024, 11, 3)),
                uncertainty: None,
                direction: None,
            })
            .with_time_arg(TimeArg {
                date: None,
                absolute: Some(time(1, 30, 0, 0)),
                iso_instant: None,
                iso_naive: None,
                offset: None,
                uncertainty: None,
                direction: None,
            });
        assert_eq!(
            b.build().utc(),
            "2024-11-03T06:30:00Z".parse::<DateTime<Utc>>().unwrap()
        );
    }

    /// `strip_to_start_of_day` used to `panic!` when midnight itself was in
    /// the gap. Santiago springs forward *at* midnight, so that branch was
    /// reachable by anyone logging `-D` from Chile on the day.
    #[test]
    fn start_of_day_survives_a_zone_whose_midnight_does_not_exist() {
        // 2024-09-08 00:00 does not exist in Santiago: 23:59:59 -04 on the
        // 7th is followed by 01:00:00 -03 on the 8th.
        let noon = DatumTime::from_utc_and_tz(
            "2024-09-08T16:00:00Z".parse::<DateTime<Utc>>().unwrap(),
            "America/Santiago",
        )
        .unwrap();
        let start = strip_to_start_of_day(noon);
        assert_eq!(
            start.utc(),
            "2024-09-08T04:00:00Z".parse::<DateTime<Utc>>().unwrap(),
            "clamped to the transition — the first instant of the local day"
        );
        assert_eq!(start.offset_minutes(), -180, "post-transition offset (-03)");
    }

    /// da-yxc71: a day shift is a calendar day, not 24 h. Berlin's fall-back
    /// day (2026-10-25) is 25 h long and its spring-forward day (2026-03-29)
    /// 23 h, so 24 h back from the hour beside either change was the same
    /// day, or two days back.
    #[test]
    fn a_day_shift_is_a_calendar_day_beside_a_dst_change() {
        let berlin = |now: &str, b: TimeBuilder| {
            let zone = Zone::named("Europe/Berlin").unwrap();
            let name = Some("Europe/Berlin".to_string());
            let dt = b.build_with_uncertainty_at(now.parse().unwrap(), zone.clone(), name);
            zone.local_naive(dt.timestamp())
                .strftime("%F %T")
                .to_string()
        };
        let y = || TimeBuilder::default().with_yesterday_count(1);
        // 23:30 CET on the fall-back day.
        assert_eq!(berlin("2026-10-25T22:30:00Z", y()), "2026-10-24 00:00:00");
        // 00:30 CEST on the day after spring-forward.
        assert_eq!(berlin("2026-03-29T22:30:00Z", y()), "2026-03-29 00:00:00");
        // Forward, into the long day and out of the short one.
        let tomorrow = || TimeBuilder::default().with_yesterday_count(-1);
        assert_eq!(
            berlin("2026-10-24T21:30:00Z", tomorrow().with_quick_count(1)),
            "2026-10-25 23:25:00"
        );
        assert_eq!(
            berlin("2026-03-28T22:30:00Z", tomorrow()),
            "2026-03-29 00:00:00"
        );
        // `-q` stays elapsed time and the wall clock keeps its reading:
        // five minutes back, then the same clock a day earlier.
        assert_eq!(
            berlin("2026-10-25T22:30:00Z", y().with_quick_count(1)),
            "2026-10-24 23:25:00"
        );
        assert_eq!(
            berlin("2026-03-29T22:02:00Z", y().with_quick_count(1)),
            "2026-03-28 23:57:00"
        );
    }

    /// da-kvosn: `-t`'s offset is the zone, unless the zone already in use
    /// gives that offset at that instant: then it only says which instant
    /// (datum.day's cursor dates each reading of a repeated hour so), and
    /// the zone is kept. `Z` is UTC by name.
    #[test]
    fn an_instant_s_offset_is_the_zone_unless_the_zone_agrees() {
        let berlin = || Zone::named("Europe/Berlin").unwrap();
        let at = |t: &str| {
            TimeBuilder {
                iso_instant_override: Some(DateTime::parse_from_rfc3339(t).unwrap()),
                ..TimeBuilder::default()
            }
            .build_at(
                DatumTime::now().timestamp(),
                berlin(),
                Some("Europe/Berlin".into()),
            )
        };
        let got = |t: &str| {
            let d = at(t);
            (
                d.utc().to_rfc3339(),
                d.offset_minutes(),
                d.timezone().map(str::to_string),
            )
        };
        assert_eq!(
            got("2026-10-25T02:30:00+01:00"),
            (
                "2026-10-25T01:30:00+00:00".into(),
                60,
                Some("Europe/Berlin".into())
            )
        );
        assert_eq!(
            got("2024-06-18T22:42:00+05:00"),
            ("2024-06-18T17:42:00+00:00".into(), 300, None)
        );
        assert_eq!(
            got("2024-06-18T22:42:00Z"),
            ("2024-06-18T22:42:00+00:00".into(), 0, Some("UTC".into()))
        );
        // Offset 0 agreeing is agreement too: London's second 01:30 on its
        // fall-back night, as the cursor writes it, stays London.
        let london = TimeBuilder {
            iso_instant_override: Some(
                DateTime::parse_from_rfc3339("2026-10-25T01:30:00+00:00").unwrap(),
            ),
            ..TimeBuilder::default()
        }
        .build_at(
            DatumTime::now().timestamp(),
            Zone::named("Europe/London").unwrap(),
            Some("Europe/London".into()),
        );
        assert_eq!(
            (
                london.utc().to_rfc3339(),
                london.offset_minutes(),
                london.timezone()
            ),
            ("2026-10-25T01:30:00+00:00".into(), 0, Some("Europe/London"))
        );
    }

    /// jiff's `Timestamp` ends on 9999-12-30: a time past it is refused by its
    /// day, however the line reaches it, and never stored as that edge.
    #[test]
    fn a_time_past_the_calendar_is_refused() {
        use crate::input::time_args::TimeArgs;
        let ctx = TimeCtx::at(date(2026, 5, 5).at(12, 0, 0, 0));
        let build = |d: Option<&str>, t: Option<&str>, yesterday| {
            TimeArgs {
                date: d.map(Into::into),
                time: t.map(Into::into),
                yesterday,
                ..TimeArgs::default()
            }
            .builder(ctx)
        };
        for (d, t, y) in [
            (Some("9999-12-31"), None, 0),
            (Some("9999-12-31"), Some("10:00"), 0),
            (None, Some("9999-12-31T10:00:00"), 0),
            (None, Some("9999-12-31T10:00:00Z"), 0),
            (None, Some("+80000000h"), 0),
            (Some("-9999-01-01"), None, 0),
        ] {
            assert!(build(d, t, y).is_err(), "{d:?} {t:?}");
        }
        // A shift is checked though `-d` names the day, and `-q` as `-t -N` is.
        for shift in [
            TimeBuilder {
                time_offset: SignedDuration::from_hours(80_000_000),
                ..TimeBuilder::default()
            },
            TimeBuilder::default().with_quick_count(-1_000_000_000),
        ] {
            let shift = TimeBuilder {
                date_override: Some(date(2026, 5, 5)),
                ..shift
            };
            assert!(shift.in_range(ctx).is_err());
        }
        let err = build(Some("9999-12-31"), None, 0).err().unwrap();
        assert!(err.to_string().contains("9999-12-31"), "{err}");

        // `-y` counts back from the day, and what lands inside is kept.
        assert!(build(Some("9999-12-31"), None, 2).is_ok());
        let last = build(Some("9999-12-29"), Some("23:59"), 0).unwrap();
        let zone = Zone::named("Etc/GMT+12").unwrap();
        let t = last.build_at(
            DatumTime::now().timestamp(),
            zone,
            Some("Etc/GMT+12".into()),
        );
        assert_eq!(
            t.utc(),
            "9999-12-30T11:59:00Z".parse::<DateTime<Utc>>().unwrap()
        );
    }
}
