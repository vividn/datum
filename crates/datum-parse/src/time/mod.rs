//! Time parsing and representation.
//!
//! Submodules mirror the layout the R2 bead calls for (and the original
//! datum `src/time/` TS module):
//!
//! * [`context`] — `TimeCtx` / `DefaultDirection`: what ambiguous input
//!   resolves against.
//! * [`uncertainty`] — `Uncertainty` + `UncertaintyUnit` (the granularity
//!   label formerly called `PrecisionUnit`) + `±N[unit]` suffix parsing.
//! * [`datum_time`] — `DatumTime` (jiff's `ZonedDateTime`, and its uncertainty).
//! * [`instant`] — `Instant`, exact where jiff's `Timestamp` has an edge.
//! * [`rfc3339`] — an instant as text, as it is stored and signed.
//! * [`resolve`] — the one local→UTC resolution utility (`Zone`, `Resolved`,
//!   `ZoneTimeline`). Every wall-clock→instant conversion goes through it;
//!   `clippy.toml` disallows the jiff calls it wraps.
//! * [`date`] — `-d` / `--date` argument parsing (`DateArg`).
//! * [`time`] — `-t` / `--time` argument parsing (`TimeArg`).
//! * [`dur`] — duration-argument parsing.
//! * [`builder`] — `TimeBuilder` composes stacked flags into a `DatumTime`.
//! * [`human_time`] — doc-anchor stub; canonical impl is
//!   `datum_commands::render::action::format_timestamp`.
//! * [`get_timezone`] — doc-anchor stub; canonical impl is
//!   `datum_parse::input::time_args::resolve_timezone`.

pub mod builder;
#[cfg(feature = "native")]
pub mod clock;
pub mod context;
pub mod date;
pub mod datum_time;
pub mod dur;
pub mod get_timezone;
pub mod human_time;
pub mod instant;
pub mod months;
pub mod resolve;
pub mod rfc3339;
// `time::time` stutters, but the module is named for its content like its
// siblings `date` and `dur`, and `pub use` below flattens it — no caller
// ever writes the doubled path.
#[allow(clippy::module_inception)]
pub mod time;
pub mod uncertainty;

pub use self::builder::TimeBuilder;
#[cfg(feature = "native")]
pub use self::clock::{now_timestamp, system_timestamp};
pub use self::context::{DefaultDirection, TimeCtx};
pub use self::date::{add_days, parse_date, ymd, ymd_hm, DateArg};
pub use self::datum_time::DatumTime;
pub use self::dur::{
    format_human_duration, format_iso_duration, is_whole_days, parse_duration, parse_iso_duration,
    quick_uncertainty_for_count, DurationPrecision,
};
pub use self::instant::{Instant, LocalTime};
pub use self::months::{month_abbr, month_from_word};
#[cfg(feature = "native")]
pub use self::resolve::on_readers_clock;
pub use self::resolve::{
    fixed_offset_minutes, iana_names, Resolved, Zone, ZoneSegment, ZoneTimeline,
};
pub use self::rfc3339::{parse_millis, parse_rfc3339, parse_utc, TimestampExt};
pub use self::time::{count_stacked_flag, parse_time, TimeArg};
pub use self::uncertainty::{
    parse_uncertainty, split_direction_suffix, split_uncertainty, uncertainty_iso, Direction,
    Uncertainty, UncertaintyUnit,
};

pub use crate::input::time_args::{iana_zone, resolve_timezone};

#[cfg(test)]
mod tests;
