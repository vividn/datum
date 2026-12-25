//! An instant as a stored row says it. jiff's [`Timestamp`] ends at
//! 9999-12-30T22:00Z and knows no leap second, while a row may hold
//! `9999-12-31T23:59:59Z` or `23:59:60Z`, which reads back, is hashed and is
//! signed as it is.

use std::fmt;
use std::str::FromStr;

use jiff::tz::Offset;
use jiff::{civil, SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::error::{ParseError, Result};

/// 400 years in seconds, after which the calendar repeats: a year past jiff's
/// is read off the one like it in 1970 to 2369.
const CYCLE: i64 = 146_097 * 86_400;
const SECOND: u32 = 1_000_000_000;

/// Seconds since 1970 and the nanoseconds into that second, a second of them
/// more in a leap second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Instant {
    secs: i64,
    nanos: u32,
}

impl Instant {
    /// The first and last instants a row may hold, in the years -262143 and
    /// 262142: chrono's, which wrote the rows there are.
    pub const MIN: Instant = Instant {
        secs: -8_334_601_228_800,
        nanos: 0,
    };
    pub const MAX: Instant = Instant {
        secs: 8_210_266_876_799,
        nanos: SECOND - 1,
    };

    fn new(secs: i64, nanos: u32) -> Option<Self> {
        let t = Instant { secs, nanos };
        (Self::MIN..=Self::MAX).contains(&t).then_some(t)
    }

    pub fn from_millis(ms: i64) -> Option<Self> {
        Self::new(
            ms.div_euclid(1000),
            ms.rem_euclid(1000) as u32 * (SECOND / 1000),
        )
    }

    /// Milliseconds since 1970, floored.
    pub fn timestamp_millis(self) -> i64 {
        self.secs * 1000 + i64::from(self.nanos / (SECOND / 1000))
    }

    /// This instant as jiff's: one past its range is its edge, and a leap
    /// second the nanosecond before it.
    pub fn timestamp(self) -> Timestamp {
        let nanos = self.nanos.min(SECOND - 1) as i32;
        Timestamp::new(self.secs, nanos).unwrap_or(match self.secs {
            ..0 => Timestamp::MIN,
            _ => Timestamp::MAX,
        })
    }

    /// `by` later, `None` past [`MIN`](Self::MIN) or [`MAX`](Self::MAX). Part of
    /// a second stays in the leap second it is in; more steps out of it.
    pub fn checked_add(self, by: SignedDuration) -> Option<Self> {
        const NANOS: i64 = SECOND as i64;
        let mut secs = self.secs;
        let mut nanos = i64::from(self.nanos) + i64::from(by.subsec_nanos());
        if self.nanos >= SECOND {
            if by.as_secs() == 0 && nanos < 2 * NANOS {
                return Self::new(secs, nanos as u32);
            }
            nanos -= NANOS;
            secs += i64::from(by.is_negative());
        }
        let secs = (secs.checked_add(by.as_secs())?).checked_add(nanos.div_euclid(NANOS))?;
        Self::new(secs, nanos.rem_euclid(NANOS) as u32)
    }

    /// The time from `start` to this instant, negative where it is before it.
    pub fn since(self, start: Instant) -> SignedDuration {
        SignedDuration::new(
            self.secs - start.secs,
            self.nanos as i32 - start.nanos as i32,
        )
    }

    /// The year a clock at `offset` reads, and its reading in the year like it
    /// that jiff holds.
    fn clock(self, offset: Offset) -> (i64, civil::DateTime) {
        let secs = self.secs + i64::from(offset.seconds());
        let nanos = self.nanos.min(SECOND - 1) as i32;
        let alike = Timestamp::new(secs.rem_euclid(CYCLE), nanos).expect("in 1970 to 2369");
        let wall = Offset::UTC.to_datetime(alike);
        (i64::from(wall.year()) + 400 * secs.div_euclid(CYCLE), wall)
    }

    /// What a clock at `offset` reads, at jiff's edge past the years -9999 to
    /// 9999.
    pub fn civil(self, offset: Offset) -> civil::DateTime {
        let (year, wall) = self.clock(offset);
        (i16::try_from(year).ok())
            .and_then(|year| wall.with().year(year).build().ok())
            .unwrap_or(match year {
                ..0 => civil::DateTime::MIN,
                _ => civil::DateTime::MAX,
            })
    }

    /// RFC 3339, a year past 9999 or before 0 with its sign: at `offset`, or
    /// in UTC as `Z`; with `digits` of its fraction, or the 0, 3, 6 or 9 that
    /// say all of it.
    pub fn text(self, offset: Option<Offset>, digits: Option<usize>) -> String {
        let (year, wall) = self.clock(offset.unwrap_or(Offset::UTC));
        let nanos = self.nanos % SECOND;
        let digits = digits.unwrap_or(match nanos {
            0 => 0,
            n if n % 1_000_000 == 0 => 3,
            n if n % 1_000 == 0 => 6,
            _ => 9,
        });
        let year = match year {
            0..=9999 => format!("{year:04}"),
            _ => format!("{year:+05}"),
        };
        let second = wall.second() as u32 + self.nanos / SECOND;
        let fraction = match digits {
            0 => String::new(),
            _ => format!(".{nanos:09}")[..=digits].to_string(),
        };
        let offset = offset.map_or("Z".to_string(), offset_text);
        format!(
            "{year}{}:{second:02}{fraction}{offset}",
            wall.strftime("-%m-%dT%H:%M")
        )
    }

    /// `2026-05-11T12:00:00.500+00:00`: a stored column, whose order is its
    /// text's.
    pub fn to_rfc3339(self) -> String {
        self.text(Some(Offset::UTC), None)
    }
}

impl From<Timestamp> for Instant {
    fn from(t: Timestamp) -> Self {
        let ns = t.as_nanosecond();
        Instant {
            secs: ns.div_euclid(SECOND.into()) as i64,
            nanos: ns.rem_euclid(SECOND.into()) as u32,
        }
    }
}

/// As a message says it: `2026-05-11 12:00:00.500 UTC`.
impl fmt::Display for Instant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = self.text(None, None).replace('T', " ");
        write!(f, "{} UTC", text.trim_end_matches('Z'))
    }
}

/// As JSON says it: `2026-05-11T12:00:00.500Z`.
impl From<Instant> for String {
    fn from(t: Instant) -> Self {
        t.text(None, None)
    }
}

impl TryFrom<String> for Instant {
    type Error = ParseError;

    fn try_from(s: String) -> Result<Self> {
        s.parse()
    }
}

/// Read a stored column, whose spelling may be laxer than RFC 3339's.
impl FromStr for Instant {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self> {
        Ok(LocalTime::parse(s, false)?.at)
    }
}

/// `+02:00`.
pub fn offset_text(offset: Offset) -> String {
    let minutes = offset.seconds() / 60;
    let sign = if minutes < 0 { '-' } else { '+' };
    format!("{sign}{:02}:{:02}", minutes.abs() / 60, minutes.abs() % 60)
}

/// The offset `secs` east of UTC, `None` a day or more from it: no clock's,
/// though jiff has some.
pub fn offset_of(secs: i32) -> Option<Offset> {
    Offset::from_seconds(secs)
        .ok()
        .filter(|_| secs.abs() < 86_400)
}

/// An instant on a clock at an offset, with no zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub at: Instant,
    pub offset: Offset,
}

impl LocalTime {
    /// What the clock reads, as [`Instant::civil`].
    pub fn civil(self) -> civil::DateTime {
        self.at.civil(self.offset)
    }

    pub fn to_rfc3339(self) -> String {
        self.at.text(Some(self.offset), None)
    }

    /// [`to_rfc3339`](Self::to_rfc3339), its fraction cut.
    pub fn to_rfc3339_secs(self) -> String {
        self.at.text(Some(self.offset), Some(0))
    }

    /// The clock's date, `2026-05-11`, also past jiff's years.
    pub fn date_text(self) -> String {
        let mut text = self.to_rfc3339_secs();
        text.truncate(text.len() - "T12:00:00+00:00".len());
        text
    }

    /// Read RFC 3339, `strict` or as laxly as a stored column has always been
    /// read: a year of any length with a sign, one digit for two, spaces
    /// between, `UTC` for `Z` and an offset with no colon.
    pub fn parse(s: &str, strict: bool) -> Result<Self> {
        let mut read = Reader { rest: s, strict };
        read.local_time()
            .filter(|_| read.rest.is_empty())
            .ok_or_else(|| ParseError::InvalidTime(format!("{s:?} is not an RFC 3339 time")))
    }
}

struct Reader<'a> {
    rest: &'a str,
    strict: bool,
}

impl Reader<'_> {
    fn gap(&mut self) {
        if !self.strict {
            self.rest = self.rest.trim_start();
        }
    }

    fn one_of(&mut self, chars: &[char]) -> Option<char> {
        let c = self.rest.chars().next().filter(|c| chars.contains(c))?;
        self.rest = &self.rest[c.len_utf8()..];
        Some(c)
    }

    fn digits(&mut self, least: usize, most: usize) -> Option<&str> {
        let digits = self.rest.bytes().take_while(u8::is_ascii_digit).count();
        let (n, rest) = self.rest.split_at(digits.min(most));
        self.rest = rest;
        (n.len() >= least).then_some(n)
    }

    /// `before`, then a number of `width` digits, or of fewer read laxly.
    fn number(&mut self, before: &[char], width: usize) -> Option<i64> {
        if !before.is_empty() {
            self.one_of(before)?;
        }
        self.gap();
        let least = if self.strict { width } else { 1 };
        let n = self.digits(least, width)?.parse().ok()?;
        Some(n)
    }

    fn year(&mut self) -> Option<i64> {
        self.gap();
        match (!self.strict).then(|| self.one_of(&['+', '-'])).flatten() {
            None => self.number(&[], 4),
            Some(sign) => {
                let year: i64 = self.digits(1, usize::MAX)?.parse().ok()?;
                Some(if sign == '-' { -year } else { year })
            }
        }
    }

    fn local_time(&mut self) -> Option<LocalTime> {
        let year = self.year()?;
        self.gap();
        let month = self.number(&['-'], 2)?;
        self.gap();
        let day = self.number(&['-'], 2)?;
        let hour = self.number(&['T', 't', ' '], 2)?;
        self.gap();
        let minute = self.number(&[':'], 2)?;
        self.gap();
        let second = self.number(&[':'], 2)?;
        let mut nanos = 0;
        if self.one_of(&['.']).is_some() {
            nanos = format!("{:0<9}", self.digits(1, usize::MAX)?)[..9]
                .parse()
                .ok()?;
        }
        self.gap();
        let offset = self.offset()?;
        self.gap();

        let leap = second == 60;
        let alike = 2000 + year.rem_euclid(400);
        let wall = civil::Date::new(alike as i16, month as i8, day as i8).ok()?;
        let time = civil::Time::new(
            hour as i8,
            minute as i8,
            (second - i64::from(leap)) as i8,
            0,
        );
        let secs = (Offset::UTC
            .to_timestamp(wall.to_datetime(time.ok()?))
            .ok()?)
        .as_second();
        let secs = (year.checked_sub(alike)? / 400)
            .checked_mul(CYCLE)?
            .checked_add(secs)?;
        let at = Instant::new(
            secs.checked_sub(offset.seconds().into())?,
            nanos + if leap { SECOND } else { 0 },
        )?;
        Some(LocalTime { at, offset })
    }

    fn offset(&mut self) -> Option<Offset> {
        if self.one_of(&['Z', 'z']).is_some() {
            return Some(Offset::UTC);
        }
        let name = self.rest.get(..3).filter(|_| !self.strict);
        if name.is_some_and(|name| name.eq_ignore_ascii_case("utc")) {
            self.rest = &self.rest[3..];
            return Some(Offset::UTC);
        }
        // U+2212 is the minus sign proper.
        let sign = self.one_of(&['+', '-', '\u{2212}'])?;
        let hours: i32 = self.digits(2, 2)?.parse().ok()?;
        if self.strict {
            self.one_of(&[':'])?;
        } else {
            let gap = |c: char| c == ':' || c.is_whitespace();
            self.rest = self.rest.trim_start_matches(gap);
        }
        let minutes: i32 = self.digits(2, 2)?.parse().ok()?;
        let secs = (hours * 60 + minutes) * 60;
        offset_of(if sign == '+' { secs } else { -secs }).filter(|_| minutes < 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_past_jiffs_reads_back_and_is_its_edge_in_jiff() {
        for (text, jiffs) in [
            ("9999-12-31T23:59:59.999Z", Timestamp::MAX),
            ("+10240-09-12T08:00:00Z", Timestamp::MAX),
            ("+262142-12-31T23:59:59.999999999Z", Timestamp::MAX),
            ("-262143-01-01T00:00:00Z", Timestamp::MIN),
            (
                "-0001-02-28T00:00:00Z",
                "-000001-02-28T00:00:00Z".parse().unwrap(),
            ),
            (
                "0000-02-29T00:00:00Z",
                "0000-02-29T00:00:00Z".parse().unwrap(),
            ),
            (
                "2016-12-31T23:59:60.5Z",
                "2016-12-31T23:59:59.999999999Z".parse().unwrap(),
            ),
        ] {
            let t: Instant = text.parse().unwrap();
            assert_eq!(t.timestamp(), jiffs, "{text}");
            assert_eq!(String::from(t).replace(".500Z", ".5Z"), text);
        }
        for text in ["+262143-01-01T00:00:00Z", "-262144-12-31T23:59:59Z"] {
            assert!(text.parse::<Instant>().is_err(), "{text}");
        }
        assert_eq!(Instant::MAX.civil(Offset::UTC), civil::DateTime::MAX);
        assert_eq!(Instant::MIN.civil(Offset::UTC), civil::DateTime::MIN);
        assert_eq!(
            Instant::MAX.checked_add(SignedDuration::from_nanos(1)),
            None
        );
        assert_eq!(
            Instant::MIN.checked_add(SignedDuration::from_nanos(-1)),
            None
        );
    }

    /// What each reader takes, and to which instant: chrono 0.4.44's, which
    /// read every row before.
    #[test]
    fn a_stored_column_is_read_laxer_than_rfc_3339() {
        let noon = "2024-01-05T12:00:00Z".parse::<Instant>().unwrap();
        for (text, strict) in [
            ("2024-01-05T12:00:00+00:00", true),
            ("2024-01-05 14:00:00.0000000009+02:00", true),
            ("2024-01-05t06:30:00\u{2212}05:30", true),
            ("2024-01-05T14:00:00+0200", false),
            ("2024-1-5 12:0:0 UTC", false),
            ("+2024 - 01 - 05T 12 : 00 : 00 z ", false),
        ] {
            let read = |strict| LocalTime::parse(text, strict).ok().map(|t| t.at);
            assert_eq!(read(false), Some(noon), "{text}");
            assert_eq!(read(true), strict.then_some(noon), "{text}");
        }
        // A 60th second is read in any minute.
        let leap = "2024-01-05T12:30:60Z".parse::<Instant>().unwrap();
        assert_eq!(leap.to_rfc3339(), "2024-01-05T12:30:60+00:00");
        for text in [
            "",
            "2024-01-05",
            "2024-01-05T12:00Z",
            "2024-01-05T12:00:00",
            "2024-01-05T12:00:00.Z",
            "2024-01-05T12:00:61Z",
            "2024-01-05T24:00:00Z",
            "2023-02-29T12:00:00Z",
            "2024-01-05T12:00:00+24:00",
            "2024-01-05T12:00:00+02",
            "2024-01-05T12:00:00+02:60",
            "2024-01-05T12:00:00Z!",
        ] {
            assert!(text.parse::<Instant>().is_err(), "{text}");
        }
    }
}
