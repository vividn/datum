//! Parse duration arguments, plus the ISO-8601 duration helper and the
//! `split_unit` lexer used by both duration and uncertainty parsing.

use jiff::SignedDuration;

use crate::error::{ParseError, Result};
use crate::time::uncertainty::Uncertainty;
use crate::time::uncertainty::UncertaintyUnit;

/// Parse a duration string into a `SignedDuration`, a day being 24 h.
/// Supports:
///   "5"        → 5 minutes (default unit)
///   "5m"/"5min" → 5 minutes
///   "2h"       → 2 hours
///   "1d"       → 1 day
///   "10m30s"   → 10 minutes 30 seconds (compound)
///   "1h30m"    → 1 hour 30 minutes (compound)
///   "1:30"     → 1 hour 30 min
///   "1:15:30"  → 1h 15m 30s
///   "PT5M"     → ISO 8601
///
/// ## Colon-form contract (read carefully — the rightmost field shifts)
///
/// The colon form is anchored by part count, and the 2-part case is
/// deliberately read as `HH:MM`, *not* `MM:SS`:
///
/// ```text
///   2 parts → HH:MM        1:30       = 1h30m,  0:30 = 30 min
///   3 parts → HH:MM:SS     1:15:30    = 1h15m30s
///   4 parts → DD:HH:MM:SS  1:00:00:00 = 1 day
/// ```
///
/// So the rightmost field is *minutes* for the 2-part form but *seconds* for
/// the 3- and 4-part forms. This is intentional: people read a bare `1:30`
/// stopwatch-style as one-thirty (an hour and a half), which is the common
/// bare-duration case, while the longer forms want second-precision.
///
/// This is a deliberate divergence from datum-v2, whose colon form was
/// *seconds*-anchored across all part counts
/// (`[[[[years:]days:]hours:]minutes:]seconds`), so v2's `1:30` meant
/// 1 min 30 sec — 60× shorter. See `docs/parity-audit/parsing.md`
/// (`parseDurationStr.ts`) for the divergence record.
///
/// A leading sign is the whole duration's, as v2's is: `-1h30m` and `-1:30`
/// are 90 minutes back, not 30 (da-ciajj). No sign stands anywhere else.
pub fn parse_duration(s: &str) -> Result<SignedDuration> {
    let (negative, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    if body.contains(['+', '-']) {
        return Err(ParseError::InvalidTime(s.to_string()));
    }
    let dur = parse_unsigned_duration(body)?;
    Ok(if negative { -dur } else { dur })
}

/// A duration in whole days and nothing finer (`3d`, `2days`, `P3D`): the
/// one a full-day time takes (da-s6ech). `30m`, `13:00`, `1d2h`, `24h`, a
/// bare number (minutes) and a zero (`0d`) are not.
pub fn is_whole_days(s: &str) -> bool {
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    let n = match s.strip_prefix('P') {
        Some(iso) => iso.strip_suffix('D'),
        None => ["days", "day", "d"].iter().find_map(|u| s.strip_suffix(u)),
    };
    n.is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()) && n.bytes().any(|b| b != b'0'))
}

fn parse_unsigned_duration(s: &str) -> Result<SignedDuration> {
    // ISO 8601 duration
    if s.starts_with("PT") || s.starts_with("P") {
        return parse_iso_duration(s);
    }

    // Colon-separated: HH:MM, HH:MM:SS or DD:HH:MM:SS
    if s.contains(':') {
        let weights: &[f64] = match s.split(':').count() {
            2 => &[3600.0, 60.0],
            3 => &[3600.0, 60.0, 1.0],
            4 => &[86400.0, 3600.0, 60.0, 1.0],
            _ => return Err(ParseError::InvalidTime(s.to_string())),
        };
        let mut total = 0.0;
        for (part, w) in s.split(':').zip(weights) {
            let n: i64 = part
                .parse()
                .map_err(|_| ParseError::InvalidTime(s.to_string()))?;
            total += n as f64 * w;
        }
        return seconds(total, s);
    }

    parse_compound_duration(s)
}

/// Parse one-or-more `<number><unit>` segments. A single trailing bare
/// number (no unit) defaults to minutes for back-compat with `"5"`.
fn parse_compound_duration(s: &str) -> Result<SignedDuration> {
    if s.is_empty() {
        return Err(ParseError::InvalidTime(s.to_string()));
    }
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut total_secs = 0.0;
    let mut segments = 0;

    while i < bytes.len() {
        let digits_start = i;
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
            i += 1;
        }
        if i == digits_start {
            return Err(ParseError::InvalidTime(s.to_string()));
        }
        let num_str = &s[digits_start..i];
        let n: f64 = num_str
            .parse()
            .map_err(|_| ParseError::InvalidTime(s.to_string()))?;

        let unit_start = i;
        while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
            i += 1;
        }
        let unit = &s[unit_start..i];

        let secs = match unit {
            "s" | "sec" | "secs" | "second" | "seconds" => n.trunc(),
            "m" | "min" | "mins" | "minute" | "minutes" => (n * 60.0).trunc(),
            "h" | "hr" | "hrs" | "hour" | "hours" => (n * 3600.0).trunc(),
            "d" | "day" | "days" => (n * 86400.0).trunc(),
            "" => {
                // Bare number is only allowed as the entire input (default: minutes).
                if segments != 0 || i != bytes.len() {
                    return Err(ParseError::InvalidTime(s.to_string()));
                }
                (n * 60.0).trunc()
            }
            _ => {
                return Err(ParseError::InvalidTime(format!(
                    "Unknown duration unit: '{unit}'"
                )))
            }
        };
        total_secs += secs;
        segments += 1;
    }

    if segments == 0 {
        return Err(ParseError::InvalidTime(s.to_string()));
    }
    seconds(total_secs, s)
}

/// How [`seconds`]'s refusal starts, which `--expires` reads as too long
/// (da-vzx67).
pub(crate) const OUT_OF_RANGE: &str = "Duration out of range";

/// The longest duration read, in seconds: about 292 million years, so that
/// its milliseconds fit an i64.
const MOST_SECS: i64 = i64::MAX / 1000;

/// `secs` as a duration, refused past [`MOST_SECS`] (da-20lte).
fn seconds(secs: f64, s: &str) -> Result<SignedDuration> {
    // `as` saturates, and a saturated i64 is past `MOST_SECS`.
    let secs = secs as i64;
    if secs.unsigned_abs() > MOST_SECS as u64 {
        return Err(ParseError::InvalidTime(format!("{OUT_OF_RANGE}: '{s}'")));
    }
    Ok(SignedDuration::from_secs(secs))
}

/// Uncertainty produced by `n` stacked `-q` flags. The offset scaling is
/// linear (5 min per flag), but uncertainty is capped at 150s (±2.5m) for the
/// first four and steps up to 300s (±5m) once the user stacks 5+ `-q`s —
/// at that point the stacked offset is coarse enough that 5-min-resolution
/// is more honest than claiming 2.5-min uncertainty.
pub fn quick_uncertainty_for_count(n: u32) -> Uncertainty {
    if n == 0 {
        return Uncertainty::exact();
    }
    let seconds = if n >= 5 { 300 } else { 150 };
    Uncertainty {
        seconds,
        unit: UncertaintyUnit::Minute,
    }
}

pub(crate) fn split_unit(s: &str) -> (&str, &str) {
    let idx = s
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphabetic())
        .last()
        .map(|(i, _)| i)
        .unwrap_or(s.len());
    (&s[..idx], &s[idx..])
}

/// Canonical ISO 8601 duration parser: `PT5M`, `PT1H30M`, `P1DT5H`, `P3W`,
/// optional leading `-` for negative spans. Unknown unit letters,
/// unparseable numbers, and trailing residue are all errors — the parser
/// never silently coerces a malformed segment to zero. This is the single
/// home for ISO-8601 duration parsing across the workspace; `datum-core`'s
/// `Dur` delegates here.
pub fn parse_iso_duration(s: &str) -> Result<SignedDuration> {
    let err = || ParseError::InvalidTime(format!("Invalid ISO 8601 duration: '{s}'"));
    let (sign, body) = match s.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, s),
    };
    let rest = body.strip_prefix('P').ok_or_else(err)?;
    if rest.is_empty() {
        return Err(err());
    }

    // Week form (`PnW`) is mutually exclusive with the rest of the grammar.
    if rest.ends_with('W') && !rest.contains('T') {
        let n: f64 = rest[..rest.len() - 1].parse().map_err(|_| err())?;
        return seconds(sign * n * 7.0 * 86400.0, s);
    }

    let mut total: f64 = 0.0;
    let mut buf = String::new();
    let mut seen_t = false;
    let mut had_any = false;

    for c in rest.chars() {
        if c == 'T' {
            if seen_t || !buf.is_empty() {
                return Err(err());
            }
            seen_t = true;
        } else if c.is_ascii_digit() || c == '.' || c == ',' {
            buf.push(if c == ',' { '.' } else { c });
        } else {
            if buf.is_empty() {
                return Err(err());
            }
            let n: f64 = buf.parse().map_err(|_| err())?;
            buf.clear();
            let secs = match (seen_t, c) {
                (false, 'Y') => n * 365.0 * 86400.0,
                (false, 'M') => n * 30.0 * 86400.0,
                (false, 'D') => n * 86400.0,
                (true, 'H') => n * 3600.0,
                (true, 'M') => n * 60.0,
                (true, 'S') => n,
                _ => return Err(err()),
            };
            total += secs;
            had_any = true;
        }
    }

    // Trailing digits with no unit, or no segments at all, are malformed.
    if !buf.is_empty() || !had_any {
        return Err(err());
    }
    seconds(sign * total, s)
}

/// Format a duration as a canonical ISO 8601 string (`PT0S`,
/// `PT5M`, `PT1H30M`, `P1D`, `-PT5M`). Round-trips with
/// [`parse_iso_duration`].
pub fn format_iso_duration(d: SignedDuration) -> String {
    let total = d.as_secs();
    if total == 0 {
        return "PT0S".to_string();
    }
    let sign = if total < 0 { "-" } else { "" };
    let mut secs = total.unsigned_abs();
    let days = secs / 86400;
    secs %= 86400;
    let hours = secs / 3600;
    secs %= 3600;
    let mins = secs / 60;
    secs %= 60;

    let mut out = String::from(sign);
    out.push('P');
    if days > 0 {
        out.push_str(&format!("{days}D"));
    }
    if hours > 0 || mins > 0 || secs > 0 {
        out.push('T');
        if hours > 0 {
            out.push_str(&format!("{hours}H"));
        }
        if mins > 0 {
            out.push_str(&format!("{mins}M"));
        }
        if secs > 0 {
            out.push_str(&format!("{secs}S"));
        }
    }
    out
}

/// How small a unit a human-readable duration is allowed to name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationPrecision {
    /// Seconds are named whenever they are non-zero and the span is under
    /// an hour: `45s`, `2m5s`, `1h2m`. For a duration something actually
    /// lasted, where the seconds are information.
    Seconds,
    /// Sub-minute detail is dropped once the span reaches a minute:
    /// `45s`, `2m`, `1h2m`. For relative ages, where a ticking seconds
    /// field is churn rather than information.
    Minutes,
}

/// Format a duration the way a person says it — the counterpart to
/// [`format_iso_duration`], which is the storage form.
///
/// There used to be three copies of this in `datum-commands` rendering
/// the same input different ways (`1h2m` vs `1h02m`, `4m` vs `2m05s`,
/// and a third that would have said `0m` for forty seconds had its two
/// callers not each guarded the sub-minute case themselves). One rule,
/// chosen deliberately once (da-qpx4):
///
/// * **At most the two most significant units**, largest first, and a
///   zero smaller unit is omitted — `1h`, `1h2m`, `2m`, `2m5s`, `45s`.
/// * **No zero padding** (`1h2m`, not `1h02m`), which keeps the output
///   re-parseable by [`parse_duration`]. Columns are aligned by the
///   caller measuring width, not by padding here.
/// * **No days unit**: `26h` says more in a stats total than `1d2h`.
/// * Below a minute the seconds are always named, whatever the
///   precision — a span never renders as `0m`.
/// * The sign is dropped; callers that show direction render their own
///   (`in …` / `… ago`).
pub fn format_human_duration(secs: i64, precision: DurationPrecision) -> String {
    let secs = secs.abs();
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    match (h, m, s) {
        (0, 0, s) => format!("{s}s"),
        (0, m, s) if s > 0 && precision == DurationPrecision::Seconds => format!("{m}m{s}s"),
        (0, m, _) => format!("{m}m"),
        (h, 0, _) => format!("{h}h"),
        (h, m, _) => format!("{h}h{m}m"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_days_are_days_and_nothing_finer() {
        for s in ["3d", "1day", "2days", "P3D", "-1d", "+2d"] {
            assert!(is_whole_days(s), "{s}");
        }
        for s in [
            "30m", "13:00", "1d2h", "24h", "1440", "1.5d", "PT72H", "P1DT2H", "d", "P", "0", "0d",
            "P0D",
        ] {
            assert!(!is_whole_days(s), "{s}");
        }
    }

    #[test]
    fn human_duration_names_two_units_unpadded() {
        use DurationPrecision::Seconds;
        assert_eq!(format_human_duration(0, Seconds), "0s");
        assert_eq!(format_human_duration(45, Seconds), "45s");
        assert_eq!(format_human_duration(125, Seconds), "2m5s");
        assert_eq!(format_human_duration(240, Seconds), "4m");
        assert_eq!(format_human_duration(3600, Seconds), "1h");
        // Seconds fall off above the hour: two units, never three.
        assert_eq!(format_human_duration(3725, Seconds), "1h2m");
        assert_eq!(format_human_duration(93_600, Seconds), "26h");
        // Negative spans render their magnitude.
        assert_eq!(format_human_duration(-125, Seconds), "2m5s");
    }

    #[test]
    fn minute_precision_drops_seconds_but_never_prints_zero_minutes() {
        use DurationPrecision::Minutes;
        assert_eq!(format_human_duration(125, Minutes), "2m");
        // The trap the third copy left for its next caller: forty
        // seconds is `40s`, not `0m`.
        assert_eq!(format_human_duration(40, Minutes), "40s");
        assert_eq!(format_human_duration(3725, Minutes), "1h2m");
    }

    #[test]
    fn human_duration_round_trips_through_parse_duration() {
        for secs in [45_i64, 125, 240, 3600, 3725, 93_600] {
            let rendered = format_human_duration(secs, DurationPrecision::Seconds);
            assert_eq!(
                parse_duration(&rendered).unwrap().as_secs(),
                // Seconds are dropped above the hour, so compare against
                // what the rendering actually claims.
                if secs >= 3600 { secs - secs % 60 } else { secs },
                "{rendered}"
            );
        }
    }

    #[test]
    fn a_duration_past_the_range_is_an_error_not_a_panic() {
        for s in [
            "99999999999999999999d",
            "9223372036854775s1s",
            "106751991168d",
            "106751991167300d106751991167300d",
            "2562047788015215:00",
            "106751991168:00:00:00",
            "P300000000Y",
            "P20000000000W",
            "-99999999999999999999d",
            &"9".repeat(400),
        ] {
            assert!(
                matches!(parse_duration(s), Err(ParseError::InvalidTime(_))),
                "{s}"
            );
        }
        // The largest still parse.
        assert_eq!(
            parse_duration("106751991167d").unwrap(),
            SignedDuration::from_hours(106751991167 * 24)
        );
    }

    #[test]
    fn iso_rejects_unknown_unit() {
        // Q is not a known unit — must error, not silently parse as zero.
        assert!(parse_iso_duration("PT5Q").is_err());
    }

    #[test]
    fn iso_rejects_unparseable_number() {
        assert!(parse_iso_duration("PTxM").is_err());
    }

    #[test]
    fn iso_rejects_empty_body() {
        assert!(parse_iso_duration("PT").is_err());
        assert!(parse_iso_duration("P").is_err());
    }

    #[test]
    fn iso_rejects_trailing_digits() {
        // A number with no unit is malformed.
        assert!(parse_iso_duration("PT5").is_err());
    }

    #[test]
    fn non_ascii_after_the_number_is_an_error_not_a_panic() {
        // A UTF-8 lead byte read as Latin-1 (Â, Ã) is alphabetic; the unit
        // scan once stepped into the character and sliced inside it.
        for s in ["30±5", "5é", "5µs"] {
            assert!(parse_duration(s).is_err(), "{s}");
        }
    }

    #[test]
    fn iso_parses_well_known_compound() {
        let d = parse_iso_duration("P1Y2M3DT4H5M6S").unwrap();
        let expect = 365 * 86400 + 2 * 30 * 86400 + 3 * 86400 + 4 * 3600 + 5 * 60 + 6;
        assert_eq!(d.as_secs(), expect);
    }

    #[test]
    fn iso_parses_week_and_negative() {
        assert_eq!(parse_iso_duration("P3W").unwrap().as_secs(), 3 * 7 * 86400);
        assert_eq!(parse_iso_duration("-PT5M").unwrap().as_secs(), -300);
    }

    #[test]
    fn iso_round_trips_through_formatter() {
        for d in [
            SignedDuration::ZERO,
            SignedDuration::from_mins(5),
            SignedDuration::from_secs(3600 + 30 * 60),
            SignedDuration::from_hours(24),
            SignedDuration::from_secs(-(86400 + 5 * 3600 + 6)),
        ] {
            let s = format_iso_duration(d);
            assert_eq!(
                parse_iso_duration(&s).unwrap(),
                d,
                "round-trip failed for {s}"
            );
        }
    }

    #[test]
    fn format_zero_is_pt0s() {
        assert_eq!(format_iso_duration(SignedDuration::ZERO), "PT0S");
    }
}
