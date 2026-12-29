//! `DatumTime` — the canonical timestamp stored on every entry.

use jiff::civil;
use jiff::tz::{Offset, TimeZone};
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use serde::{Deserialize, Serialize};

use crate::entry_id::DATE_ONLY_PRECISION;
use crate::error::Result;
use crate::time::builder::{in_calendar, outside_calendar};
use crate::time::date::ymd;
use crate::time::instant::{offset_of, Instant, LocalTime};
use crate::time::resolve::{iana, Zone};

/// A time as stored: jiff's [`ZonedDateTime`], an instant in a zone, whose offset is
/// always the zone's there and never a second number to drift from it.
///
/// A time whose zone is unknown ([`timezone`](Self::timezone) is `None`) is in
/// a fixed zone with no IANA name.
///
/// A row can say what no `ZonedDateTime` does: a zone name nothing resolves, an offset
/// its zone does not have there (`datum check tz` names both), v2's `UTC+2`, an
/// instant past jiff's range. What is stored is never changed by reading it, so
/// such a time keeps what its row says beside the nearest one, its offset
/// there in a nameless zone. Moving it ([`at_utc`](Self::at_utc)) reads its
/// zone again.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(from = "Row", into = "Row")]
pub struct DatumTime {
    zoned: ZonedDateTime,
    /// What the row says, but its uncertainty, where `zoned` says another.
    row: Option<Box<Row>>,
    /// How precisely this instant is known, as the ISO-8601 duration of the
    /// ± radius (`"PT5M"` for `±5m`, `"P1D"` for a date-only entry). Written
    /// by `TimeBuilder::build_with_uncertainty` from a `-q` stack or an
    /// explicit `±N`, and stored in `entries.at_uncertainty`.
    ///
    /// `None` means *unknown* — we were not told how precisely the time is
    /// known — which is **not** the claim "this time is exact". Same rule as
    /// [`timezone`](Self::timezone), for the same reason: naming a precision we were not
    /// given invents history. Renderers that need a floor may *choose* to
    /// treat unknown as second-exact, but they choose it locally and say so;
    /// the field itself makes no such claim.
    ///
    /// Deliberately **absent from the `content_hash` preimage** — see the
    /// note on `datum_core::entry::compute_hash`.
    ///
    /// [`Uncertainty::to_iso`]: crate::time::Uncertainty::to_iso
    pub uncertainty: Option<String>,
}

/// A [`DatumTime`] as JSON says it (`edit`, `jsonl`, an entry in a file).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Row {
    utc: Instant,
    offset_minutes: i32,
    timezone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    uncertainty: Option<String>,
}

impl From<Row> for DatumTime {
    fn from(r: Row) -> Self {
        DatumTime::from_stored(r.utc, r.offset_minutes, r.timezone.as_deref())
            .with_uncertainty(r.uncertainty)
    }
}

impl From<DatumTime> for Row {
    fn from(t: DatumTime) -> Self {
        Row {
            utc: t.utc(),
            offset_minutes: t.offset_minutes(),
            timezone: t.timezone().map(str::to_string),
            uncertainty: t.uncertainty,
        }
    }
}

/// Its zone unknown.
impl From<LocalTime> for DatumTime {
    fn from(t: LocalTime) -> Self {
        DatumTime::from_stored(t.at, t.offset.seconds() / 60, None)
    }
}

/// By instant, offset and zone name: `ZonedDateTime`'s own is by instant alone.
impl PartialEq for DatumTime {
    fn eq(&self, other: &Self) -> bool {
        self.says() == other.says() && self.uncertainty == other.uncertainty
    }
}

/// The zone `minutes` east with no IANA name. jiff's fixed zone at zero is
/// `UTC` by name, a claim nobody made, so that one is jiff's unknown zone,
/// which reads as +00:00 and names none.
fn nameless(minutes: i32) -> TimeZone {
    match minutes.checked_mul(60).map(Offset::from_seconds) {
        Some(Ok(offset)) if offset != Offset::UTC => TimeZone::fixed(offset),
        _ => TimeZone::unknown(),
    }
}

impl DatumTime {
    /// The time a row says, exactly: its instant, its offset in minutes and
    /// its zone name, `None` where the zone is unknown. To name a zone and have
    /// its offset, [`from_utc_and_tz`](Self::from_utc_and_tz).
    pub fn from_stored(
        utc: impl Into<Instant>,
        offset_minutes: i32,
        timezone: Option<&str>,
    ) -> Self {
        let utc = utc.into();
        let at = utc.timestamp();
        let zone = timezone
            .and_then(iana)
            .filter(|zone| zone.to_offset(at).seconds() / 60 == offset_minutes)
            .unwrap_or_else(|| nameless(offset_minutes));
        let mut t = DatumTime {
            zoned: at.to_zoned_datetime(zone),
            row: None,
            uncertainty: None,
        };
        if t.says() != (utc, offset_minutes, timezone) {
            t.row = Some(Box::new(Row {
                utc,
                offset_minutes,
                timezone: timezone.map(str::to_string),
                uncertainty: None,
            }));
        }
        t
    }

    /// Construct `DatumTime` from a UTC instant and a zone name
    /// ([`Zone::named`]). Returns `InvalidTime` if the name isn't recognised.
    pub fn from_utc_and_tz(utc: impl Into<Instant>, timezone: &str) -> Result<Self> {
        let utc = utc.into();
        let offset = (Zone::named(timezone)?.offset_at(utc.timestamp())).seconds() / 60;
        Ok(Self::from_stored(utc, offset, Some(timezone)))
    }

    pub fn with_uncertainty(mut self, uncertainty: Option<String>) -> Self {
        self.uncertainty = uncertainty;
        self
    }

    fn says(&self) -> (Instant, i32, Option<&str>) {
        match self.row.as_deref() {
            Some(r) => (r.utc, r.offset_minutes, r.timezone.as_deref()),
            None => (
                self.zoned.timestamp().into(),
                self.zoned.offset().seconds() / 60,
                self.zoned.time_zone().iana_name(),
            ),
        }
    }

    /// The instant as jiff's, one past its range (9999-12-30T22:00Z) at its
    /// edge. What a row says exactly is [`utc`](Self::utc).
    pub fn timestamp(&self) -> Timestamp {
        self.zoned.timestamp()
    }

    /// The instant, exactly.
    pub fn utc(&self) -> Instant {
        self.says().0
    }

    /// Minutes east of UTC (-300 for UTC-5).
    pub fn offset_minutes(&self) -> i32 {
        self.says().1
    }

    /// The IANA zone name (`America/Chicago`), or `None` when the zone is
    /// unknown.
    ///
    /// `None` is not the claim `"UTC"`: a legacy-datum backup may carry an
    /// offset with no `tz` key, and naming a zone we were not given both
    /// invents history and contradicts the offset (da-vfbq). A fixed offset
    /// (`-z +2`) is written as `None` too; a `UTC±H[:MM]` name, as v2 writes
    /// one, still reads ([`Zone::named`]).
    pub fn timezone(&self) -> Option<&str> {
        self.says().2
    }

    /// This time moved to `utc` in its own zone, with the zone's offset there,
    /// or in the same offset where the zone is unknown. Returns `InvalidTime`
    /// if its zone isn't a name [`Zone::named`] reads.
    pub fn at_utc(&self, utc: impl Into<Instant>) -> Result<Self> {
        let moved = match self.timezone() {
            Some(name) => Self::from_utc_and_tz(utc, name)?,
            None => Self::from_stored(utc, self.offset_minutes(), None),
        };
        Ok(moved.with_uncertainty(self.uncertainty.clone()))
    }

    /// This time `by` of elapsed time later, in its own zone. Returns
    /// `InvalidTime`, naming where it would land, on a day no typed time may
    /// have ([`TimeBuilder::in_range`](super::TimeBuilder::in_range)).
    pub fn shifted(&self, by: SignedDuration) -> Result<Self> {
        let Some(utc) = self.utc().checked_add(by) else {
            return Err(outside_calendar(format!(
                "{} shifted by {by:#}",
                self.utc()
            )));
        };
        self.placed(utc)
    }

    /// The end of a stretch `by` long that starts here, or the start of one
    /// that ends here where `by` is negative, counted as
    /// [`plus`](Self::plus) counts it. Returns `InvalidTime` past the
    /// calendar, as [`shifted`](Self::shifted) does.
    pub fn end_after(&self, by: SignedDuration) -> Result<Self> {
        match self.days_after(by) {
            Some(utc) => self.placed(utc),
            None => self.shifted(by),
        }
    }

    fn placed(&self, utc: Instant) -> Result<Self> {
        // At its edge, `civil` cannot say the day.
        if [civil::DateTime::MIN, civil::DateTime::MAX].contains(&utc.civil(Offset::UTC)) {
            return Err(outside_calendar(utc));
        }
        let moved = self.at_utc(utc)?;
        let day = moved.civil().date();
        match in_calendar(day) {
            true => Ok(moved),
            false => Err(outside_calendar(ymd(day))),
        }
    }

    /// A whole day rather than an instant: its uncertainty is the date-only
    /// marker.
    pub fn is_full_day(&self) -> bool {
        self.uncertainty.as_deref() == Some(DATE_ONLY_PRECISION)
    }

    /// The instant `by` after this one, or before it where negative. From a
    /// full day, whole days are calendar days in its zone, so one is 23 or
    /// 25 h across a DST change; any other duration is elapsed time. Past the
    /// calendar it is the calendar's edge.
    pub fn plus(&self, by: SignedDuration) -> Instant {
        self.days_after(by)
            .or_else(|| self.utc().checked_add(by))
            .unwrap_or(match by.is_negative() {
                true => Instant::MIN,
                false => Instant::MAX,
            })
    }

    /// Midnight whole calendar days `by` from a full day, `None` for any other
    /// start or duration, or past `civil`'s years.
    fn days_after(&self, by: SignedDuration) -> Option<Instant> {
        let whole = by.as_secs() % 86_400 == 0 && by.subsec_nanos() == 0;
        if !self.is_full_day() || by.is_zero() || !whole {
            return None;
        }
        let zone = Zone::of(self).ok()?;
        let day = zone.wall(self.utc()).date().checked_add(by).ok()?;
        Some(zone.resolve(day.into()).for_boundary().into())
    }

    /// The duration from `start` to this time, none where it is before it:
    /// calendar days between two full days, whole seconds otherwise.
    pub fn since(&self, start: &DatumTime) -> SignedDuration {
        let secs = match self.is_full_day() && start.is_full_day() {
            true => (self.civil().date())
                .duration_since(start.civil().date())
                .as_secs(),
            false => self.utc().since(start.utc()).as_secs(),
        };
        SignedDuration::from_secs(secs.max(0))
    }

    /// The offset (in minutes) its zone has at its instant, which a row can
    /// contradict: `datum check tz` compares the two. `Ok(None)` when the zone
    /// is unknown, with no claim to check. Returns `InvalidTime` if it isn't a
    /// name [`Zone::named`] reads.
    pub fn expected_offset_minutes(&self) -> Result<Option<i32>> {
        let Some(name) = self.timezone() else {
            return Ok(None);
        };
        let offset = Zone::named(name)?.offset_at(self.timestamp());
        Ok(Some(offset.seconds() / 60))
    }

    /// The instant on its own clock; on UTC's where the offset is no clock's.
    pub fn local_time(&self) -> LocalTime {
        LocalTime {
            at: self.utc(),
            offset: offset_of(self.offset_minutes().saturating_mul(60)).unwrap_or(Offset::UTC),
        }
    }

    /// What the wall clock read, in its own zone.
    pub fn civil(&self) -> civil::DateTime {
        self.local_time().civil()
    }

    /// The instant as v2's `toDatumTime` writes it into an entry's data:
    /// `{utc, o, tz}`, `utc` to the millisecond with a `Z`, `o` the offset
    /// in hours, `tz` the zone's name (absent when unknown). What a
    /// `*_time` data key stores (da-x15of).
    pub fn to_v2_json(&self) -> serde_json::Value {
        let minutes = self.offset_minutes();
        let o = match minutes % 60 {
            0 => serde_json::json!(minutes / 60),
            _ => serde_json::json!(f64::from(minutes) / 60.0),
        };
        let mut v = serde_json::json!({
            "utc": self.utc().text(None, Some(3)),
            "o": o,
        });
        if let Some(tz) = self.timezone() {
            v["tz"] = tz.into();
        }
        v
    }

    /// Read a v2 time block (`{utc, o?, tz?}`), as [`to_v2_json`] writes it
    /// and as v2import keeps it. `o` and `tz` are read independently: an
    /// absent `tz` leaves the zone `None` rather than naming UTC (da-vfbq).
    /// `o` is in hours and may be fractional (India +5.5, Nepal +5.75); it
    /// is rounded, not truncated, so the minutes survive. A `day: true`, which
    /// a log's `at=<day>` alone carries and nothing stores, is a whole day; an
    /// `uncertainty`, an `at=`'s `±`, is the column's.
    ///
    /// [`to_v2_json`]: Self::to_v2_json
    pub fn from_v2_json(v: &serde_json::Value) -> Option<Self> {
        let utc: Instant = v.get("utc")?.as_str()?.parse().ok()?;
        let offset = v["o"].as_f64().map_or(0, |o| (o * 60.0).round() as i32);
        let uncertainty = match v["day"] == true {
            true => Some(DATE_ONLY_PRECISION.to_string()),
            false => (v["uncertainty"].as_str())
                .and_then(|u| crate::time::uncertainty_iso(u).ok().flatten()),
        };
        Some(DatumTime::from_stored(utc, offset, v["tz"].as_str()).with_uncertainty(uncertainty))
    }
}

#[cfg(feature = "native")]
impl DatumTime {
    /// Snapshot the current moment using the host's local timezone.
    ///
    /// Routes through [`crate::time::clock`]: tests can install a
    /// [`crate::time::clock::MockClock`] on the current thread to make
    /// `now()` return a fixed instant; production code installs nothing
    /// and falls through to [`crate::time::clock::SystemClock`].
    ///
    /// Requires the `native` feature (default-on); disable when targeting
    /// `wasm32-unknown-unknown` and construct via [`DatumTime::from_utc_and_tz`]
    /// with an explicit timezone.
    pub fn now() -> Self {
        crate::time::clock::now()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read by jiff, not by the parser under test.
    fn at(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    /// da_he4rvtji: the last day is the wall clock's, and a stored time past
    /// the calendar shifts back into it.
    #[test]
    fn shifted_stops_at_the_calendar() {
        let t = |utc, tz| DatumTime::from_utc_and_tz(at(utc), tz).unwrap();
        let hours = SignedDuration::from_hours;
        let last = t("9999-12-29T12:00:00Z", "UTC");
        let later = at("9999-12-29T23:00:00Z");
        assert_eq!(last.shifted(hours(11)).unwrap().timestamp(), later);
        assert!(last.shifted(hours(12)).is_err());
        assert!(t("9999-12-29T12:00:00Z", "Asia/Tokyo")
            .shifted(hours(3))
            .is_err());
        for by in [SignedDuration::MIN, SignedDuration::MAX] {
            assert!(last.shifted(by).is_err());
        }
        let edge = Instant::MAX.since(last.utc());
        assert!(last.shifted(hours(edge.as_hours())).is_err());
        let past: Instant = "+10240-09-12T08:00:00Z".parse().unwrap();
        let past = DatumTime::from_utc_and_tz(past, "UTC").unwrap();
        let back = past.shifted(hours(-24 * 3_000_000)).unwrap();
        assert_eq!(back.timestamp(), at("2026-12-23T08:00:00Z"));
    }

    /// A move takes the zone's offset at the new instant: winter (CST) to
    /// summer (CDT).
    #[test]
    fn a_move_across_dst_takes_the_offset_there() {
        let t = DatumTime::from_utc_and_tz(at("2024-01-15T12:00:00Z"), "America/Chicago").unwrap();
        assert_eq!(t.offset_minutes(), -360);
        let moved = t.at_utc(at("2024-07-15T12:00:00Z")).unwrap();
        assert_eq!(moved.offset_minutes(), -300);
    }

    /// A full day's days are calendar days, 23 and 25 h across Berlin's DST
    /// changes, there and back; a clock time's are 24 h each, as is one with
    /// half a second beside it.
    #[test]
    fn a_full_days_day_is_a_calendar_day() {
        let day = SignedDuration::from_hours(24);
        let full = |s| {
            (DatumTime::from_utc_and_tz(at(s), "Europe/Berlin").unwrap())
                .with_uncertainty(Some("P1D".into()))
        };
        // `later` is 24 h and half a second after `from`, `earlier` 24 h before `to`.
        for (from, to, hours, later, earlier) in [
            (
                "2026-03-28T23:00:00Z",
                "2026-03-29T22:00:00Z",
                23,
                "2026-03-29T23:00:00.5Z",
                "2026-03-28T22:00:00Z",
            ),
            (
                "2026-10-24T22:00:00Z",
                "2026-10-25T23:00:00Z",
                25,
                "2026-10-25T22:00:00.5Z",
                "2026-10-24T23:00:00Z",
            ),
        ] {
            let (from, to) = (full(from), full(to));
            assert_eq!((from.plus(day), to.plus(-day)), (to.utc(), from.utc()));
            assert_eq!(to.since(&from), day);
            assert_eq!(from.since(&to), SignedDuration::ZERO);
            assert_eq!(to.plus(SignedDuration::ZERO), to.utc());
            let half = SignedDuration::from_millis(500);
            assert_eq!(from.plus(day + half), at(later).into());

            let (from, to) = (from.with_uncertainty(None), to.with_uncertainty(None));
            assert_eq!(to.plus(-day), at(earlier).into());
            assert_eq!(to.since(&from), SignedDuration::from_hours(hours));
        }
    }

    /// Past the calendar is its edge, not a panic.
    #[test]
    fn a_duration_past_the_calendar_reaches_its_edge() {
        let t = DatumTime::from_stored(at("2026-01-01T00:00:00Z"), 0, None);
        for t in [t.clone().with_uncertainty(Some("P1D".into())), t] {
            assert_eq!(t.plus(SignedDuration::MIN), Instant::MIN);
            assert_eq!(t.plus(SignedDuration::MAX), Instant::MAX);
        }
    }

    /// What a row says is read back as it says it, also where no jiff zone or
    /// instant says it.
    #[test]
    fn a_stored_time_reads_back_as_stored() {
        let at = |s: &str| s.parse::<Instant>().unwrap();
        for (utc, offset, zone) in [
            (
                "2024-01-15T12:00:00.123456789Z",
                -360,
                Some("America/Chicago"),
            ),
            ("2024-01-15T12:00:00Z", 0, Some("UTC")),
            ("2024-01-15T12:00:00Z", 0, None),
            ("2024-01-15T12:00:00Z", 330, None),
            // Local mean time: -5:50:36, stored in minutes.
            ("1880-01-15T12:00:00.5Z", -350, Some("America/Chicago")),
            // v2's name for a fixed offset, a name nothing resolves, and
            // another's case.
            ("2024-01-15T12:00:00Z", 120, Some("UTC+2")),
            ("2024-01-15T12:00:00Z", 60, Some("Mars/Base")),
            ("2024-01-15T12:00:00Z", -360, Some("america/chicago")),
            ("2024-01-15T12:00:00Z", 0, Some("Local")),
            // Logged under tzdata 2025b, before Vancouver's rules changed.
            ("2026-12-22T18:00:00Z", -480, Some("America/Vancouver")),
            // An offset no clock has, and instants jiff has none for.
            ("2024-01-15T12:00:00Z", 2000, Some("Mars/Base")),
            ("2024-01-15T12:00:00Z", i32::MAX, None),
            ("9999-12-31T22:00:00Z", 60, Some("Europe/Berlin")),
            ("2016-12-31T23:59:60Z", 0, Some("UTC")),
        ] {
            let t = DatumTime::from_stored(at(utc), offset, zone);
            let read = (t.utc(), t.offset_minutes(), t.timezone());
            assert_eq!(read, (at(utc), offset, zone));
            let json = serde_json::to_string(&t).unwrap();
            assert_eq!(serde_json::from_str::<DatumTime>(&json).unwrap(), t);
        }
    }

    /// jiff's fixed zone at zero is `UTC` by name, and its times are equal
    /// where their instants are: neither is so here.
    #[test]
    fn an_unknown_zone_at_zero_is_not_utc() {
        let noon = at("2024-01-15T12:00:00Z");
        let (unknown, utc) = (
            DatumTime::from_stored(noon, 0, None),
            DatumTime::from_stored(noon, 0, Some("UTC")),
        );
        assert_ne!(unknown, utc);
        assert_eq!(unknown.zoned.time_zone().iana_name(), None);
        assert_eq!(utc.zoned.time_zone().iana_name(), Some("UTC"));
        assert!(unknown.row.is_none() && utc.row.is_none());
    }

    /// v2's `{utc, o, tz}`: `o` is whole hours where it can be, and a
    /// fractional negative offset (Marquesas, −9:30) survives the round trip.
    #[test]
    fn v2_json_round_trips_its_offset() {
        for (zone, o) in [
            ("Pacific/Marquesas", serde_json::json!(-9.5)),
            ("Asia/Kolkata", serde_json::json!(5.5)),
            ("America/Chicago", serde_json::json!(-6)),
        ] {
            let t = DatumTime::from_utc_and_tz(at("2024-01-15T12:00:00Z"), zone).unwrap();
            let v = t.to_v2_json();
            assert_eq!(v["o"], o, "{zone}");
            assert_eq!(v["utc"], "2024-01-15T12:00:00.000Z");
            assert_eq!(DatumTime::from_v2_json(&v), Some(t), "{zone}");
        }
    }

    #[test]
    fn a_move_in_a_zone_nothing_resolves_is_refused() {
        let noon = at("2024-01-15T12:00:00Z");
        let t = DatumTime::from_stored(noon, 0, Some("Mars/Olympus_Mons"));
        assert!(t.at_utc(noon).is_err());
    }

    /// A zone-less time is not a claim about a zone, so there is nothing for
    /// the offset to disagree with, and a move keeps it (da-vfbq).
    #[test]
    fn absent_timezone_has_no_expected_offset() {
        let t = DatumTime::from_stored(at("2024-01-15T12:00:00Z"), 330, None);
        assert_eq!(t.expected_offset_minutes().unwrap(), None);
        let moved = t.at_utc(at("2024-07-15T12:00:00Z")).unwrap();
        assert_eq!(moved.local_time().to_rfc3339(), "2024-07-15T17:30:00+05:30");
    }
}
