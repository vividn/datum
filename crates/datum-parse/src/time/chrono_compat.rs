//! Between chrono's types and jiff's, while the port to jiff runs. Every
//! conversion is here, and the port's last step deletes the module.

use chrono::{DateTime, Datelike, Duration, FixedOffset, NaiveDate, Timelike, Utc};
use jiff::civil;
use jiff::tz::Offset;
use jiff::{SignedDuration, Timestamp};

use crate::time::resolve::Zone;

/// `t` for jiff. An instant outside jiff's range (years -9999 to 9999, less a
/// day or so at each end) is read at that edge, and a leap second as the
/// nanosecond before it.
pub fn timestamp(t: DateTime<Utc>) -> Timestamp {
    let nanos = t.timestamp_subsec_nanos().min(999_999_999) as i32;
    Timestamp::new(t.timestamp(), nanos).unwrap_or(match t.timestamp() {
        ..0 => Timestamp::MIN,
        _ => Timestamp::MAX,
    })
}

/// `t` for chrono, whose range is the wider.
pub fn utc(t: Timestamp) -> DateTime<Utc> {
    const SECOND: i128 = 1_000_000_000;
    let ns = t.as_nanosecond();
    DateTime::from_timestamp(ns.div_euclid(SECOND) as i64, ns.rem_euclid(SECOND) as u32)
        .expect("jiff's range is inside chrono's")
}

/// The wall clock's reading of `t`. One outside jiff's years (-9999 to 9999)
/// is read at that edge, and a leap second as the nanosecond before it.
pub fn civil(t: &DateTime<impl chrono::TimeZone>) -> civil::DateTime {
    let t = t.naive_local();
    let Some(date) = i16::try_from(t.year())
        .ok()
        .and_then(|y| civil::Date::new(y, t.month() as i8, t.day() as i8).ok())
    else {
        return match t.year() {
            ..0 => civil::DateTime::MIN,
            _ => civil::DateTime::MAX,
        };
    };
    let nanos = t.nanosecond().min(999_999_999) as i32;
    date.at(t.hour() as i8, t.minute() as i8, t.second() as i8, nanos)
}

/// What `zone`'s wall clock reads at `t`, also past [`Timestamp`]'s range.
pub fn local_naive(zone: &Zone, t: DateTime<Utc>) -> civil::DateTime {
    civil(&t.with_timezone(&zone.offset_at(timestamp(t))))
}

/// The instant a UTC clock reads `wall` at.
pub fn read_as_utc(wall: civil::DateTime) -> DateTime<Utc> {
    NaiveDate::from_ymd_opt(wall.year().into(), wall.month() as u32, wall.day() as u32)
        .and_then(|d| {
            d.and_hms_nano_opt(
                wall.hour() as u32,
                wall.minute() as u32,
                wall.second() as u32,
                wall.subsec_nanosecond() as u32,
            )
        })
        .expect("jiff's range is inside chrono's")
        .and_utc()
}

/// `d` for chrono, at its edge where it is past it.
pub fn duration(d: SignedDuration) -> Duration {
    let nanos = Duration::nanoseconds(d.subsec_nanos().into());
    let all = Duration::try_seconds(d.as_secs()).and_then(|s| s.checked_add(&nanos));
    all.unwrap_or(match d.is_negative() {
        true => Duration::MIN,
        false => Duration::MAX,
    })
}

/// A zone's offset for chrono.
pub fn fixed_offset(offset: Offset) -> FixedOffset {
    FixedOffset::east_opt(offset.seconds()).expect("a zone's offset is under a day")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_reading_goes_to_civil_and_back() {
        for t in [
            "2024-02-29T23:59:59.123456789Z",
            "9999-12-31T23:59:59Z",
            "-9999-01-01T00:00:00Z",
        ] {
            let t: DateTime<Utc> = t.parse().unwrap();
            assert_eq!(read_as_utc(civil(&t)), t);
        }
        assert_eq!(civil(&DateTime::<Utc>::MAX_UTC), civil::DateTime::MAX);
        assert_eq!(civil(&DateTime::<Utc>::MIN_UTC), civil::DateTime::MIN);
    }
}
