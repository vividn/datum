//! Parse `-t` / `--time` arguments, plus stacked-flag counting helpers.

use jiff::{civil, SignedDuration};

use crate::error::{ParseError, Result};
use crate::time::context::TimeCtx;
use crate::time::date::{parse_date, DateArg};
use crate::time::dur::parse_duration;
use crate::time::instant::LocalTime;
use crate::time::uncertainty::{
    parse_uncertainty, split_direction_suffix, split_uncertainty, Direction, Uncertainty,
};

/// Parsed result of a time argument (-t flag).
pub struct TimeArg {
    /// Relative shift from "now", signed (`+` future, `-` past). A bare
    /// number defaults to minutes (`-8` = 8 min ago); decimals and unit
    /// suffixes are accepted (`-3.5`, `+10m`, `-1.5h`, `+100s`), so the
    /// offset is held at second precision rather than whole minutes.
    pub offset: Option<SignedDuration>,
    pub absolute: Option<civil::Time>,
    /// Full ISO-8601 datetime with timezone suffix (`Z` or `±HH:MM`) — a
    /// fully-resolved instant, its offset kept: without `-z` it is the
    /// entry's zone (da-kvosn).
    pub iso_instant: Option<LocalTime>,
    /// ISO-8601 datetime without a timezone suffix
    /// (`2024-03-16T15:30:00`). Caller interprets the wall-clock moment
    /// in its current effective timezone.
    pub iso_naive: Option<civil::DateTime>,
    /// Date-only fallback: the input named a day rather than a clock time
    /// (`sunday`, `yesterday`, `apr29`, `2024-03-16`), so it was parsed as
    /// a `-d` argument instead. Callers route it through their date path.
    pub date: Option<DateArg>,
    pub uncertainty: Option<Uncertainty>,
    /// Trailing `+` / `-` direction hint. Forces resolution into the next
    /// (`Future`) or most-recent-prior (`Past`) occurrence. Already-pinned
    /// inputs (ISO instants, ISO naive datetimes, relative `±N` offsets)
    /// ignore the hint.
    pub direction: Option<Direction>,
}

/// Count stackable short flags like -yyy (3) or -qqqq (4).
/// Returns None if the string isn't a pure repetition of `ch`.
pub fn count_stacked_flag(s: &str, ch: char) -> Option<usize> {
    if s.starts_with('-') && s[1..].chars().all(|c| c == ch) && !s[1..].is_empty() {
        Some(s[1..].len())
    } else {
        None
    }
}

/// Parse a -t / --time argument.
/// Supports:
///   "+5" / "-8"                           relative minutes (+ = future, - = past)
///   "1513" / "15:13"                      absolute HH:MM today
///   "9:15am" / "21:30"                    absolute time today
///   "2024-03-16T15:30:00Z"                ISO-8601 instant (Z or ±HH:MM)
///   "2024-03-16T15:30:00"                 ISO-8601 datetime, no tz
///                                         (caller interprets in effective tz)
/// plus an optional trailing uncertainty `±N[unit]` / `+-N[unit]`.
///
/// Anything that names a *day* rather than a clock time falls through to
/// [`parse_date`] and comes back in [`TimeArg::date`] — so `sunday`,
/// `yesterday` and `apr29` are accepted here too, and a caller wanting
/// "either a time or a date" needs only this one call.
///
/// An unsigned integer that is not a valid clock time (e.g. `2500`) is
/// rejected rather than treated as a relative minute-offset — relative
/// offsets require an explicit leading sign (`+2500` / `-2500`). That
/// rejection is final: it does not go on to the date fallback, which
/// would refuse it in `-d`'s words.
///
/// What does not parse whole is tried as `<date> <time>` — see
/// [`parse_date_then_time`].
pub fn parse_time(s: &str, ctx: TimeCtx) -> Result<TimeArg> {
    parse_whole(s, ctx).or_else(|e| parse_date_then_time(s, ctx).ok_or(e))
}

/// `<date> <time>` (da-6yqu9): any date `-t` accepts, then any time of day
/// it accepts, joined by a space or a `T` — `2026-09-28 10:00`,
/// `sep28 22:30`, `yesterday 10am`, `2026-09-28T10`. Both halves go through
/// [`parse_whole`], so it adds no formats of its own and every form either
/// half learns joins without more work. It runs only on what does not parse
/// whole, so nothing that parsed before reads differently. A trailing
/// uncertainty belongs to the time half (`yesterday 10:00±5m`).
fn parse_date_then_time(s: &str, ctx: TimeCtx) -> Option<TimeArg> {
    s.char_indices()
        .filter(|&(_, c)| matches!(c, ' ' | 'T' | 't'))
        .find_map(|(i, _)| {
            let date = parse_whole(&s[..i], ctx).ok()?.date?;
            let time = parse_whole(&s[i + 1..], ctx).ok()?;
            let day = match date.absolute {
                Some(d) => d,
                None => date.on(ctx.reference?.date()),
            };
            Some(TimeArg {
                offset: None,
                absolute: None,
                iso_instant: None,
                iso_naive: Some(day.to_datetime(time.absolute?)),
                date: None,
                uncertainty: time.uncertainty,
                direction: time.direction,
            })
        })
}

fn parse_whole(s: &str, ctx: TimeCtx) -> Result<TimeArg> {
    // Direction suffix (`+` / `-`) sits at the very tail, after any
    // uncertainty marker. Strip it first so `3±5m+` and `3+` both work.
    let (s_no_dir, direction) = split_direction_suffix(s)?;
    let (primary, uncert_body) = split_uncertainty(s_no_dir);
    let uncertainty = uncert_body.map(parse_uncertainty).transpose()?;

    // Literal "now" → current moment (zero offset). Matches datum.
    if primary.eq_ignore_ascii_case("now") {
        return Ok(TimeArg {
            offset: Some(SignedDuration::ZERO),
            absolute: None,
            iso_instant: None,
            iso_naive: None,
            date: None,
            uncertainty,
            direction,
        });
    }

    // ISO-8601 datetime: `YYYY-MM-DDTHH:MM[:SS[.frac]][Z|±HH:MM|±HHMM]`,
    // a space standing for the `T`. We detect the date prefix before trying
    // the time-only branches, so the date portion isn't misread as a number.
    // What none of these formats takes (`2026-09-28T10`) falls through to
    // `<date> <time>`.
    if looks_like_iso_datetime(primary) {
        let iso = format!("{}T{}", &primary[..10], &primary[11..]);
        // `Z` is `+00:00`: `%z` does not read it, and RFC 3339 reads it
        // only after seconds (`…T10:00Z`).
        let iso = match iso.strip_suffix(['Z', 'z']) {
            Some(body) => format!("{body}+00:00"),
            None => iso,
        };
        // `T10:00+02:00` leaves the seconds out. A stored column may hold what
        // is no offset typed: a `UTC`, a space after it or before a colon.
        let with_offset = (iso.rfind(['+', '-', '\u{2212}']))
            .filter(|sign| !iso[..*sign].contains(" :"))
            .filter(|_| !iso.ends_with(|c: char| c.is_alphabetic() || c.is_whitespace()))
            .and_then(|sign| {
                let (wall, offset) = iso.split_at(sign);
                let read = |s: &str| LocalTime::parse(s, false).ok();
                read(&iso).or_else(|| read(&format!("{wall}:00{offset}")))
            });
        if let Some(dt) = with_offset {
            return Ok(TimeArg {
                offset: None,
                absolute: None,
                iso_instant: Some(dt),
                iso_naive: None,
                date: None,
                uncertainty,
                direction,
            });
        }
        for fmt in &[
            "%Y-%m-%dT%H:%M:%S%.f",
            "%Y-%m-%dT%H:%M:%S",
            "%Y-%m-%dT%H:%M",
        ] {
            if let Ok(naive) = civil::DateTime::strptime(fmt, &iso) {
                return Ok(TimeArg {
                    offset: None,
                    absolute: None,
                    iso_instant: None,
                    iso_naive: Some(naive),
                    date: None,
                    uncertainty,
                    direction,
                });
            }
        }
    }

    // Relative offset: an explicit leading sign opts in. The magnitude is
    // parsed by the shared duration parser, so it accepts decimals and
    // unit suffixes (`-3.5`, `+10m`, `-1.5h`, `+100s`); a bare signed
    // number still defaults to minutes (`-8` = 8 min ago, `+5` = 5 min
    // ahead). (da-5722 — previously integer-only, so `-3.5`/`-10m` fell
    // through to the generic reject below.) A space may stand before the
    // unit here, as v2 took it (`-30 minutes`); a duration elsewhere is one
    // word.
    if primary.starts_with('+') || primary.starts_with('-') {
        return parse_duration(&primary.replace(' ', ""))
            .map(|dur| TimeArg {
                offset: Some(dur),
                absolute: None,
                iso_instant: None,
                iso_naive: None,
                date: None,
                uncertainty,
                direction,
            })
            .map_err(|_| {
                ParseError::InvalidTime(format!("Cannot parse relative time offset: '{primary}'"))
            });
    }

    // Plain unsigned integer → absolute time.
    // "H" / "HH" → hours; "HMM" → 3-digit hour+minute; "HHMM" → 4-digit.
    // Datum treats 24 as next-midnight.
    if primary.parse::<i64>().is_ok() {
        if let Some(t) = plain_number_to_time(primary) {
            return Ok(TimeArg {
                offset: None,
                absolute: Some(t),
                iso_instant: None,
                iso_naive: None,
                date: None,
                uncertainty,
                direction,
            });
        }
        // Unsigned integer that isn't a valid clock time. Reject —
        // relative offsets require a leading sign. (da-4h7k: previously
        // this fell through to a minutes-offset, so `2500` silently
        // resolved to 2500 minutes from now instead of being flagged as
        // the likely `2400`/`24:00` typo it almost always is.)
        return Err(ParseError::InvalidTime(format!(
            "Cannot parse time: '{primary}' (must be HH/HHMM/HHMMSS as a \
             valid clock time; use '+{primary}' or '-{primary}' for \
             relative minutes)"
        )));
    }

    // `5am` / `5pm` / `5a` / `5p` — hour + meridian, no minutes.
    if let Some(t) = parse_hour_meridian(primary) {
        return Ok(TimeArg {
            offset: None,
            absolute: Some(t),
            iso_instant: None,
            iso_naive: None,
            date: None,
            uncertainty,
            direction,
        });
    }

    // Absolute time formats. Short-meridian forms (single-char `a`/`p`)
    // aren't supported by strptime, so we handle them explicitly.
    if let Some(t) = parse_short_meridian(primary) {
        return Ok(TimeArg {
            offset: None,
            absolute: Some(t),
            iso_instant: None,
            iso_naive: None,
            date: None,
            uncertainty,
            direction,
        });
    }
    for fmt in &["%H:%M:%S%.f", "%H:%M:%S", "%H:%M", "%I:%M%P", "%I:%M %p"] {
        if let Ok(t) = civil::Time::strptime(fmt, primary) {
            return Ok(TimeArg {
                offset: None,
                absolute: Some(t),
                iso_instant: None,
                iso_naive: None,
                date: None,
                uncertainty,
                direction,
            });
        }
    }

    // Not a clock time — try it as a date. The original `s` goes in so
    // the date parser re-reads the direction/uncertainty suffixes itself.
    if let Ok(date) = parse_date(s, ctx) {
        return Ok(TimeArg {
            offset: None,
            absolute: None,
            iso_instant: None,
            iso_naive: None,
            uncertainty: date.uncertainty.clone(),
            direction: date.direction,
            date: Some(date),
        });
    }

    Err(ParseError::InvalidTime(format!(
        "cannot parse time '{s}' — see `datum help time`"
    )))
}

/// Cheap heuristic for ISO-8601 datetime: at least 11 chars, dashes at
/// positions 4 and 7, `T` (or space) at position 10. No NLP risk — this
/// only matches structured calendar prefixes.
fn looks_like_iso_datetime(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() < 11 {
        return false;
    }
    bytes[4] == b'-'
        && bytes[7] == b'-'
        && (bytes[10] == b'T' || bytes[10] == b't' || bytes[10] == b' ')
}

/// Convert a plain-integer string (no sign, variable width) into a
/// `Time`. Mirrors datum's parseTimeStr: 1–2 digits = hours,
/// 3 digits = H:MM, 4 digits = HH:MM, 5 digits = HMMSS,
/// 6 digits = HH:MM:SS (da-xvsz — previously a 6-digit form fell
/// through to minute-offset interpretation, e.g. `-t 153045`
/// would land 153,045 minutes from now instead of at 15:30:45).
fn plain_number_to_time(s: &str) -> Option<civil::Time> {
    if s.is_empty() || s.starts_with(['+', '-']) || !s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n: i32 = s.parse().ok()?;
    // Two digits each, so none is past an i8.
    let at = |h, m, s| civil::Time::new(h as i8, m as i8, s as i8, 0).ok();
    match s.len() {
        1 | 2 => {
            // "0".."24". Datum treats 24 as next-midnight; `Time` can't
            // represent that, so we return 00:00:00 and leave the day roll
            // to the composition layer.
            if n == 24 {
                return at(0, 0, 0);
            }
            if n > 23 {
                return None;
            }
            at(n, 0, 0)
        }
        3 => {
            let h = n / 100;
            let m = n % 100;
            at(h, m, 0)
        }
        4 => {
            let h = n / 100;
            let m = n % 100;
            at(h, m, 0)
        }
        5 | 6 => {
            // HMMSS (5) or HHMMSS (6). Single-digit hour for 5-digit form;
            // full HH:MM:SS for 6-digit (da-xvsz — the previously-missing
            // arm that made `-t 153045` land 153_045 minutes from now).
            let h = n / 10000;
            let m = (n / 100) % 100;
            let sec = n % 100;
            at(h, m, sec)
        }
        _ => None,
    }
}

/// Parse an hour-only meridian form: `5am`, `5pm`, `12a`, `12p`.
fn parse_hour_meridian(s: &str) -> Option<civil::Time> {
    let lower = s.to_ascii_lowercase();
    let (num_part, meridian) = if let Some(stripped) = lower.strip_suffix("am") {
        (stripped, 'a')
    } else if let Some(stripped) = lower.strip_suffix("pm") {
        (stripped, 'p')
    } else if let Some(stripped) = lower.strip_suffix('a') {
        (stripped, 'a')
    } else {
        let stripped = lower.strip_suffix('p')?;
        (stripped, 'p')
    };
    if num_part.is_empty() || !num_part.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    // Colon-containing forms are handled by strptime's format strings.
    let n: i8 = num_part.parse().ok()?;
    if n == 0 || n > 12 {
        return None;
    }
    let h = match (meridian, n) {
        ('a', 12) => 0,
        ('a', h) => h,
        ('p', 12) => 12,
        ('p', h) => h + 12,
        _ => return None,
    };
    civil::Time::new(h, 0, 0, 0).ok()
}

/// Parse `H:MM<m>` / `H:MM:SS<m>` where `<m>` is a single-letter meridian
/// (`a` / `p`). Datum accepts these; strptime's directives require
/// the two-letter form.
fn parse_short_meridian(s: &str) -> Option<civil::Time> {
    let lower = s.to_ascii_lowercase();
    let (body, meridian) = if let Some(stripped) = lower.strip_suffix('a') {
        if stripped.ends_with("am") {
            return None; // already 2-letter; fall through to strptime
        }
        (stripped, 'a')
    } else {
        let stripped = lower.strip_suffix('p')?;
        if stripped.ends_with("pm") {
            return None;
        }
        (stripped, 'p')
    };
    // Body must include at least one `:` — bare-hour meridian is handled
    // by `parse_hour_meridian` instead.
    if !body.contains(':') {
        return None;
    }
    let t = civil::Time::strptime("%H:%M:%S%.f", body)
        .or_else(|_| civil::Time::strptime("%H:%M", body))
        .ok()?;
    let h = t.hour();
    if h > 12 {
        return None;
    }
    let shifted_h = match (meridian, h) {
        ('a', 12) => 0,
        ('a', h) => h,
        ('p', 12) => 12,
        ('p', h) => h + 12,
        _ => return None,
    };
    t.with().hour(shifted_h).build().ok()
}
