//! An instant as text, spelled as every copy has stored, hashed and signed it:
//! jiff's own `Display` and serde end in `Z` and drop a fraction's last zeros.
//! The bodies are chrono's until the port's last step; no signature names it.

use chrono::{DateTime, ParseError, SecondsFormat, Utc};
use jiff::{SignedDuration, Timestamp};

use crate::time::chrono_compat::{timestamp, utc};

/// How datum spells a [`Timestamp`], and moves one.
pub trait TimestampExt {
    /// `by` after this instant, or before it where negative; past the
    /// calendar, its edge, where jiff's `+` panics: a row may be at it.
    fn plus(self, by: SignedDuration) -> Timestamp;
    /// Milliseconds since 1970, floored as SQL's integer columns are; jiff's
    /// `as_millisecond` rounds an instant before 1970 up.
    fn timestamp_millis(self) -> i64;
    /// `2026-05-11T12:00:00.500+00:00`: a stored column, whose order is its
    /// text's. The fraction has 0, 3, 6 or 9 digits.
    fn to_rfc3339(&self) -> String;
    /// `2026-05-11T12:00:00Z`, its fraction cut.
    fn to_rfc3339_secs(&self) -> String;
}

impl TimestampExt for Timestamp {
    fn plus(self, by: SignedDuration) -> Timestamp {
        (self.saturating_add(by)).expect("only a Span can fail to add")
    }

    fn timestamp_millis(self) -> i64 {
        utc(self).timestamp_millis()
    }

    fn to_rfc3339(&self) -> String {
        utc(*self).to_rfc3339()
    }

    fn to_rfc3339_secs(&self) -> String {
        utc(*self).to_rfc3339_opts(SecondsFormat::Secs, true)
    }
}

/// Read RFC 3339 strictly. An instant past [`Timestamp`]'s range is its edge.
pub fn parse_rfc3339(s: &str) -> Result<Timestamp, ParseError> {
    DateTime::parse_from_rfc3339(s).map(|t| timestamp(t.to_utc()))
}

/// Read a stored column, whose spelling may be laxer than RFC 3339's.
pub fn parse_utc(s: &str) -> Result<Timestamp, ParseError> {
    s.parse().map(timestamp)
}

/// The milliseconds since 1970 of an RFC 3339 instant, also past
/// [`Timestamp`]'s range: what copies must agree on (an HLC, an expiry).
pub fn parse_millis(s: &str) -> Result<i64, ParseError> {
    DateTime::parse_from_rfc3339(s).map(|t| t.timestamp_millis())
}

/// `2026-05-11T12:00:00.500Z` for milliseconds since 1970, 1970 itself for
/// ones no calendar holds. [`parse_millis`] reads it back.
pub fn millis_text(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms)
        .unwrap_or_default()
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// `#[serde(with = "…")]` for a [`Timestamp`] in an entry's JSON, which ops sign.
pub mod serde_utc {
    use super::*;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(t: &Timestamp, s: S) -> Result<S::Ok, S::Error> {
        utc(*t).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Timestamp, D::Error> {
        DateTime::<Utc>::deserialize(d).map(timestamp)
    }

    /// The same for an `Option`; beside `#[serde(default)]` where it may be absent.
    pub mod option {
        use super::*;

        pub fn serialize<S: Serializer>(t: &Option<Timestamp>, s: S) -> Result<S::Ok, S::Error> {
            t.map(utc).serialize(s)
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Timestamp>, D::Error> {
            Ok(Option::<DateTime<Utc>>::deserialize(d)?.map(timestamp))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stored columns compare as text and ops sign the JSON, so neither
    /// spelling may move: `+00:00`, `Z`, and a fraction of 3, 6 or 9 digits.
    #[test]
    fn an_instant_is_spelled_as_it_always_was() {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct Row {
            #[serde(with = "serde_utc")]
            at: Timestamp,
            #[serde(default, with = "serde_utc::option")]
            gone: Option<Timestamp>,
        }
        for (text, frac) in [
            ("2026-05-11T12:00:00Z", ""),
            ("2026-05-11T12:00:00.5Z", ".500"),
            ("2026-05-11T12:00:00.12345Z", ".123450"),
            ("2026-05-11T12:00:00.12345678Z", ".123456780"),
        ] {
            let at: Timestamp = text.parse().unwrap();
            let stored = format!("2026-05-11T12:00:00{frac}+00:00");
            assert_eq!(at.to_rfc3339(), stored);
            assert_eq!(parse_utc(&stored).unwrap(), at);
            assert_eq!(at.to_rfc3339_secs(), "2026-05-11T12:00:00Z");
            let json = format!(r#"{{"at":"2026-05-11T12:00:00{frac}Z","gone":null}}"#);
            let row: Row = serde_json::from_str(&json).unwrap();
            assert_eq!(serde_json::to_string(&row).unwrap(), json);
        }
    }

    #[test]
    fn milliseconds_go_past_jiffs_range_and_floor_before_1970() {
        for text in ["9999-12-31T23:59:59.999Z", "1969-12-31T23:59:59.999Z"] {
            assert_eq!(millis_text(parse_millis(text).unwrap()), text);
        }
        assert_eq!(parse_millis("1969-12-31T23:59:59.9995Z").unwrap(), -1);
        assert_eq!(
            parse_rfc3339("9999-12-31T23:59:59Z").unwrap(),
            Timestamp::MAX
        );
        assert_eq!(Timestamp::constant(0, -500_000).timestamp_millis(), -1);
        let day = SignedDuration::from_hours(24);
        assert_eq!(Timestamp::MAX.plus(day), Timestamp::MAX);
        assert_eq!(Timestamp::MIN.plus(-day), Timestamp::MIN);
    }
}
