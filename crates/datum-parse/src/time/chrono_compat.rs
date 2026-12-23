//! Between chrono's types and jiff's, while the port to jiff runs. Every
//! conversion is here, and the port's last step deletes the module.

use chrono::{DateTime, Duration, FixedOffset, Utc};
use jiff::tz::Offset;
use jiff::{SignedDuration, Timestamp};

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

/// `d` in whole seconds for chrono, at its edge where it is past it.
pub fn duration(d: SignedDuration) -> Duration {
    Duration::try_seconds(d.as_secs()).unwrap_or(match d.is_negative() {
        true => Duration::MIN,
        false => Duration::MAX,
    })
}

/// A zone's offset for chrono.
pub fn fixed_offset(offset: Offset) -> FixedOffset {
    FixedOffset::east_opt(offset.seconds()).expect("a zone's offset is under a day")
}
