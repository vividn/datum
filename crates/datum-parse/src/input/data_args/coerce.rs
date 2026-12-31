//! Coercion phase: a raw `&str` token + classification context becomes
//! the most specific JSON [`Value`] we can.
//!
//! Layered, in evaluation order:
//! - empty / `undefined` → `None` (or `Err` when the slot is required)
//! - literal `null` → `Value::Null`
//! - literal (`rekey`'s new key names) → the string as typed
//! - a typed key — by the field's spec, or by suffix (`*time`, `*date`,
//!   `*dur`/`*duration`, `*num`/`*number`) — parses as its [`KeyType`]
//!   or is refused
//! - generic [`infer_type`] (booleans, numbers, JSON, comma arrays)

use jiff::civil;
use serde_json::Value;

use crate::error::{ParseError, Readings, Result};
use crate::input::data_args::Compat;
use crate::shape::{REF_MARK, STR_MARK};
use crate::time::date::unsigned_days_hint;
use crate::time::{
    format_iso_duration, is_whole_days, parse_date, parse_duration, parse_time, ymd, DateArg,
    DatumTime, DefaultDirection, TimeBuilder, TimeCtx, Zone,
};

use super::classify::{path_is_date, path_is_duration, path_is_number, path_is_time};

/// A key's type (da-b2f8o): declared by the field's spec, or by the key's
/// suffix (`due_date`, `wake_time`, `run_dur`, `km_num`). A typed key's
/// value parses as its type or is refused — as v2 refused an unparseable
/// time or date — and an untyped key is guessed by [`infer_type`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyType {
    /// A decimal point, `_` between digits; a comma makes a list, refused.
    Number,
    /// The text as typed, never guessed: `007` stays `"007"`.
    String,
    /// `true` or `false`.
    Bool,
    /// A day, stored `YYYY-MM-DD`.
    Date,
    /// A day and a time, stored `YYYY-MM-DDTHH:MM:SS` (an instant given
    /// with its offset is stored in UTC, `…Z`).
    DateTime,
    /// By suffix (`*time`): an instant, parsed as `-t` parses its value and
    /// stored as v2 stored it, `{utc, o, tz}` (da-x15of).
    Time,
    /// By suffix (`*dur`, `*duration`): stored as ISO 8601.
    Duration,
    /// A list of one element type (da-jhi0x): a comma always splits, a
    /// single value is a one-item list, and each element parses as its
    /// type or the whole value is refused.
    #[serde(rename = "number[]")]
    NumberList,
    #[serde(rename = "string[]")]
    StringList,
    #[serde(rename = "bool[]")]
    BoolList,
    /// Each element a slug, kept as typed.
    #[serde(rename = "ref[]")]
    RefList,
}

impl KeyType {
    /// The type a key's name gives it (`due_date`, `wake_time`), if any.
    pub fn of_suffix(path: &str) -> Option<Self> {
        [
            (path_is_time(path), Self::Time),
            (path_is_date(path), Self::Date),
            (path_is_duration(path), Self::Duration),
            (path_is_number(path), Self::Number),
        ]
        .into_iter()
        .find_map(|(hit, ty)| hit.then_some(ty))
    }

    /// Whether a stored value is one of this type, as logging it would
    /// have stored it — for `datum check`, since an entry another device
    /// wrote is merged unrefused. A null is no value, and fits.
    pub fn fits(self, v: &Value) -> bool {
        let day = |s: &str| civil::Date::strptime("%Y-%m-%d", s).is_ok();
        let at = |s: &str| civil::DateTime::strptime("%Y-%m-%dT%H:%M:%S", s).is_ok();
        match (self, v) {
            (_, Value::Null) => true,
            (ty, v) if ty.is_list() => v.as_array().is_some_and(|items| {
                items.iter().all(|v| match ty.element() {
                    Some(el) => el.fits(v),
                    None => v.is_string(),
                })
            }),
            (Self::Number, v) => v.is_number(),
            (Self::Bool, v) => v.is_boolean(),
            (Self::Date, Value::String(s)) => day(s),
            // A string is the shape before da-x15of — a clock time that lost
            // its day — whether the type came from the key's name or a spec.
            // It does not fit, so `check` lists it for `reparse --fix`.
            (Self::Time, v) => DatumTime::from_v2_json(v).is_some(),
            (Self::DateTime, Value::String(s)) => {
                at(s.strip_suffix('Z').unwrap_or(s))
                    || crate::time::LocalTime::parse(s, true).is_ok()
            }
            (_, Value::String(s)) => coerce_as(self, s, Compat::default()).is_some(),
            _ => false,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::String => "string",
            Self::Bool => "bool",
            Self::Date => "date",
            Self::DateTime => "datetime",
            Self::Time => "time",
            Self::Duration => "duration",
            Self::NumberList => "number[]",
            Self::StringList => "string[]",
            Self::BoolList => "bool[]",
            Self::RefList => "ref[]",
        }
    }

    fn is_list(self) -> bool {
        matches!(
            self,
            Self::NumberList | Self::StringList | Self::BoolList | Self::RefList
        )
    }

    /// A list's element type; `None` for `ref[]`, whose elements are text.
    fn element(self) -> Option<Self> {
        match self {
            Self::NumberList => Some(Self::Number),
            Self::StringList => Some(Self::String),
            Self::BoolList => Some(Self::Bool),
            _ => None,
        }
    }
}

/// A value as its key's type reads it, the type declared in `types` or given
/// by the key's name (`…_time`, `…_date`); `None` where nothing types the
/// key, so the caller keeps the text: an import's cell (da-tkppz, vividn,
/// 2026-11-15: an import does not change what the file says).
pub fn typed_value(
    key: &str,
    value: &str,
    types: &std::collections::BTreeMap<String, KeyType>,
) -> Option<Result<Option<Value>>> {
    types
        .get(key)
        .copied()
        .or_else(|| KeyType::of_suffix(key))?;
    let compat = Compat {
        types: Some(types),
        ..Default::default()
    };
    Some(infer_typed_value(key, value, false, compat))
}

/// Infer the JSON shape for a value: as its key's [`KeyType`] when it has
/// one, else by the generic [`infer_type`].
///
/// Returns `Ok(None)` for values the TS code would turn into `undefined`
/// (empty string, or literal `"undefined"` where it is not text after `--`).
/// Returns `Err(MissingRequiredKey)` when the slot is required and nothing
/// was supplied, and `Err(WrongType)` when a typed key's value does not parse as its type.
pub(super) fn infer_typed_value(
    path: &str,
    value: &str,
    is_required: bool,
    compat: Compat,
) -> Result<Option<Value>> {
    // The entry's own time is read from what its flags are; any other key from it.
    let compat = match path {
        "at" => Compat {
            base: compat.now.or(compat.base),
            ..compat
        },
        _ => Compat {
            time_flags: None,
            ..compat
        },
    };
    // `at` is the entry's time whatever a spec declares of a key by that name.
    let declared = compat
        .types
        .filter(|_| path != "at")
        .and_then(|t| t.get(path))
        .copied()
        .or_else(|| KeyType::of_suffix(path));
    // After `--`, a key of text reads `null` and `undefined` as any word
    // there (da_q71xgetm, da_fg385cjg).
    let text = matches!(declared, None | Some(KeyType::String | KeyType::StringList));
    let word = compat.verbatim && text;
    // `undefined` / empty → undefined; error if required.
    if value.is_empty() || (value.eq_ignore_ascii_case("undefined") && !word) {
        if is_required {
            return Err(ParseError::MissingRequiredKey(path.to_string()));
        }
        return Ok(None);
    }

    // Free text after `--`, joined by `-S`/`-I`, is stored as typed: no comma
    // splits it, no word is a number or a literal (da_99ngjevn). A typed key
    // still reads as its type.
    if compat.verbatim && declared.is_none() {
        return Ok(Some(Value::String(value.to_string())));
    }

    // Literal null pass-through: a JSON null, as in v2 (da-revva). The
    // string is `'"null"'`, the JSON-quote escape, or `null` after `--`.
    if value.eq_ignore_ascii_case("null") && !word {
        return Ok(Some(Value::Null));
    }
    if compat.literal {
        // Quotes still escape: `a='"b c"'` names the key `b c`.
        let name = match json(value) {
            Some(Value::String(s)) => s,
            _ => value.to_string(),
        };
        return Ok(Some(Value::String(name)));
    }

    let state_key = match path {
        "state.id" => Some("state"),
        "following_state" => Some(path),
        _ => None,
    };
    if let Some(state) = state_key.and_then(|key| bracket_value(key, value)) {
        return state.map(Some);
    }

    let Some(ty) = declared else {
        if state_key.is_some() && !compat.string_state {
            return Ok(state_value(value));
        }
        return bracket_value(path, value).map_or_else(|| Ok(infer_type(value)), |v| v.map(Some));
    };
    if ty.is_list() {
        return match coerce_list(ty, value, compat) {
            Ok(items) => Ok(Some(Value::Array(items))),
            Err(hint) => Err(ParseError::WrongType {
                key: path.to_string(),
                ty: ty.name(),
                value: value.to_string(),
                hint,
            }),
        };
    }
    // Quoted, an `at=` is read as a time all the same.
    let value = match path {
        "at" => value.trim_matches('"'),
        _ => value,
    };
    // da-johpu: the flags alone are a day and the key alone a shift, of the
    // midnight that day is stored as. So the two are asked as one line, the
    // key one more `-t`.
    if let Some(flags) = compat.time_flags {
        let key = parse_time(value, time_ctx(compat));
        if let (Ok(flags), Ok(key)) = (flags.builder_anchored(TimeCtx::now()), key) {
            let names_day = key.date.is_some();
            let line = (flags.with_time_arg(key))
                .shift_needs_clock()?
                .in_range(time_ctx(compat))?;
            // da_tz9b1sq2: a key naming a day is that whole day, as `-t` is,
            // and so is one that leaves the flags' day without a clock (`now`).
            let whole = names_day || line.is_only_date();
            if let (true, Some((day, _))) = (whole, instant(value, compat, false)) {
                let mut day = day.to_v2_json();
                day["day"] = true.into();
                return Ok(Some(day));
            }
        }
    }
    // da-s6ech: held to whole days once the line's time is known.
    if let (true, Some(part_day)) = (path == "dur", compat.part_day) {
        part_day.replace((!is_whole_days(value)).then(|| value.to_string()));
    }
    // da_0vpacpfn: the entry's time keeps the `±` typed on it, as `-t`'s does,
    // or `-q`'s own.
    let stated = match compat.time_flags {
        Some(_) => instant(value, compat, false).and_then(|(at, _)| at.uncertainty),
        None if path == "at" => parse_time(value, time_ctx(compat))
            .ok()
            .and_then(|t| t.uncertainty?.to_iso()),
        None => None,
    };
    let with_stated = |mut v: Value| {
        if let Some(iso) = &stated {
            v["uncertainty"] = iso.as_str().into();
        }
        Some(v)
    };
    // da-job98: a wall time a fall-back night repeats is two instants, and
    // which is the person's to say, as of `-t` (da-6i7l1).
    if let (KeyType::Time, Some(later)) = (ty, compat.later) {
        if let (Some((first, _)), Some((second, _))) =
            (instant(value, compat, false), instant(value, compat, true))
        {
            if first.utc() != second.utc() {
                return match later.get(path) {
                    Some(&later) => {
                        Ok(with_stated(if later { second } else { first }.to_v2_json()))
                    }
                    None => Err(ParseError::RepeatedTime(Readings::new(
                        format!("{path}="),
                        &first,
                        &second,
                    ))),
                };
            }
        }
    }
    match coerce_as(ty, value, compat) {
        // da-1ekos: `dur=+5` keeps its sign, forward from the entry's time.
        Some(Value::String(d)) if path == "dur" && value.starts_with('+') => {
            Ok(Some(Value::String(format!("+{d}"))))
        }
        Some(v) => Ok(with_stated(v)),
        // The entry's own time and duration keep their own parsers, and
        // their own refusals (`dur=1h±5m` is a duration with uncertainty).
        None if ENTRY_KEYS.contains(&path) => Ok(infer_type(value)),
        None => Err(ParseError::WrongType {
            key: path.to_string(),
            ty: ty.name(),
            value: value.to_string(),
            hint: wrong_type_hint(ty, value),
        }),
    }
}

/// The keys that place the entry rather than describe it.
const ENTRY_KEYS: [&str; 4] = ["dur", "at", "start_time", "end_time"];

/// `value` as a `ty`, or `None` when it is not one.
///
/// Relative forms (`+30`, `-1h`) and day words (`sunday`, `yesterday`)
/// resolve against `compat.base` (the entry's effective occur-time, in
/// its zone) when supplied — `wake_time=+30` with `-t 10:00` is 10:30 on
/// the entry's day. With no base anchor a date that parses but cannot be
/// resolved is kept as typed; a time or datetime resolves against the
/// wall clock.
/// Data args face `Nearest`: an unmarked `finish_time=sunday` means the
/// Sunday closest to the entry, not one a week out.
fn coerce_as(ty: KeyType, value: &str, compat: Compat) -> Option<Value> {
    let text = |s: String| Some(Value::String(s));
    match ty {
        KeyType::Number => infer_type(value).filter(Value::is_number),
        KeyType::Bool => infer_type(value).filter(Value::is_boolean),
        // A string is never a reference: `ref://x` is stored as its literal.
        KeyType::String if value.starts_with(REF_MARK) => text(format!("{STR_MARK}{value}")),
        KeyType::String => text(value.to_string()),
        KeyType::Duration => text(format_iso_duration(parse_duration(value).ok()?)),
        KeyType::Date => {
            // Relative day offsets (`nextDate=+3`) count from the entry's day.
            let d = parse_date(value, time_ctx(compat)).ok()?;
            match resolve_date_arg(&d, base_local(compat)) {
                Some(day) => text(ymd(day)),
                None => infer_type(value),
            }
        }
        KeyType::Time => Some(instant(value, compat, false)?.0.to_v2_json()),
        // The same instant (da-iqzxa), stored as its wall clock in the
        // entry's zone, or in UTC when the value gave its own offset.
        KeyType::DateTime => {
            let (at, zoned) = instant(value, compat, false)?;
            text(if zoned {
                at.utc().text(None, Some(0))
            } else {
                let t = at.civil();
                format!("{}{}", ymd(t.date()), t.strftime("T%H:%M:%S"))
            })
        }
        _ => coerce_list(ty, value, compat).ok().map(Value::Array),
    }
}

/// `value` as `-t` composes its own, from the entry's time in its zone: a
/// day word is that day's midnight, and an ISO instant is read in its own
/// offset, `Z` being UTC (da-kvosn).
/// With it, whether the value was an instant given with its offset. A wall
/// time a fall-back night repeats is its `later` reading, or its first.
/// Beside a log's flags it is one more `-t` (da_1gnq4u12): `-q` and `-t ±N`
/// shift it. A key that is a whole datetime keeps its own day.
fn instant(value: &str, compat: Compat, later: bool) -> Option<(DatumTime, bool)> {
    let ctx = time_ctx(compat);
    let t = parse_time(value, ctx).ok()?;
    let zoned = t.iso_instant.is_some();
    let base = compat.base.cloned().or_else(wall_clock)?;
    let mut flags = compat.time_flags.cloned().unwrap_or_default();
    (flags.full_day, flags.timezone) = (false, None);
    if zoned || t.iso_naive.is_some() {
        (flags.date, flags.yesterday) = (None, 0);
        flags.time.take_if(|t| !t.starts_with(['+', '-']));
    }
    let at = TimeBuilder {
        later,
        ..flags.builder_anchored(ctx).ok()?
    }
    .with_time_arg(t)
    .in_range(ctx)
    .ok()?
    .build_with_uncertainty_at(
        base.timestamp(),
        Zone::of(&base).ok()?,
        base.timezone().map(str::to_string),
    );
    Some((at, zoned))
}

/// A list-typed value's elements (da-jhi0x), or the refusal's hint: the
/// first element that is not its element type, or a bracket value that does
/// not read as a list (da-igesg) — `[3d,4]` is never the fragments «[3d» and
/// «4]». The bracket form gives its elements, read as every value is
/// ([`json`], da-0d7e1: `[a,b]` is «a» and «b»); otherwise the value is a list already,
/// as if marked with a leading comma: `8,8,6` and `8` split as `,8,8,6`
/// and `,8` would, and `a, b` is the one element «a, b». A quoted string is
/// one element, `'a,b'` «a,b», as [`json`] reads it.
fn coerce_list(
    ty: KeyType,
    value: &str,
    compat: Compat,
) -> std::result::Result<Vec<Value>, String> {
    let items: Vec<String> = match bracket_list(value) {
        Some(Some(a)) => a
            .into_iter()
            .map(|v| match v {
                Value::String(s) => s,
                v => v.to_string(),
            })
            .collect(),
        Some(_) => {
            // The example is in the key's own element type (da-80ox9).
            let (bracket, plain) = match ty {
                KeyType::NumberList => ("[8,6]", "8,6"),
                KeyType::BoolList => ("[true,false]", "true,false"),
                KeyType::RefList => (r#"["issue:a","issue:b"]"#, "issue:a,issue:b"),
                _ => (r#"["a","b"]"#, "a,b"),
            };
            return Err(format!(
                ": the bracket form is JSON: {bracket}, or write {plain}"
            ));
        }
        // A quoted string is one element, read as an untyped key reads it:
        // `'a,b'` is «a,b» (da-zv7qy).
        None => match value.starts_with(['\'', '"']).then(|| json(value)) {
            Some(Some(Value::String(s))) => vec![s],
            _ => {
                let marked = if value.starts_with(',') {
                    value.to_string()
                } else {
                    format!(",{value}")
                };
                comma_items(&marked)
                    .map(|items| items.into_iter().map(str::to_string).collect())
                    .unwrap_or_else(|| vec![value.to_string()])
            }
        },
    };
    items
        .into_iter()
        .enumerate()
        .map(|(i, item)| {
            match ty.element() {
                Some(el) => coerce_as(el, &item, compat),
                None => Some(Value::String(item.clone())),
            }
            .ok_or_else(|| {
                let el = ty.element().map_or("ref", KeyType::name);
                format!(": element {} {item:?} is not a {el}", i + 1)
            })
        })
        .collect()
}

/// What to say after a refusal: a decimal comma is a list (da-fwsre), and
/// the point is how a decimal is written; a day count takes a sign.
fn wrong_type_hint(ty: KeyType, value: &str) -> String {
    if ty == KeyType::Date {
        return unsigned_days_hint(value).map_or_else(String::new, |hint| format!(": {hint}"));
    }
    let typed_list = value.starts_with('[');
    if ty != KeyType::Number || typed_list || !infer_type(value).is_some_and(|v| v.is_array()) {
        return String::new();
    }
    let point = value.replace(',', ".");
    match infer_type(&point) {
        Some(Value::Number(_)) => format!(": a comma makes a list; a decimal is {point}"),
        _ => ": a comma makes a list".to_string(),
    }
}

/// What ambiguous data-arg values resolve against: the entry's own
/// occur-time when it has one, else the wall clock.
fn time_ctx(compat: Compat) -> TimeCtx {
    TimeCtx::now()
        .anchored_at(base_local(compat))
        .facing(DefaultDirection::Nearest)
}

/// The entry's time as a wall clock in its own zone.
fn base_local(compat: Compat) -> Option<civil::DateTime> {
    compat.base.map(DatumTime::civil)
}

/// The wall clock, where there is one: what a `*_time` value resolves
/// against on a line with no entry time.
fn wall_clock() -> Option<DatumTime> {
    #[cfg(feature = "native")]
    return Some(DatumTime::now());
    #[cfg(not(feature = "native"))]
    None
}

/// The calendar day a parsed [`DateArg`] names. Pinned dates stand alone;
/// a relative day-offset (`+3`, `-7`, `0`, `yesterday`) needs a base, and
/// yields `None` without one.
fn resolve_date_arg(d: &DateArg, base: Option<civil::DateTime>) -> Option<civil::Date> {
    d.absolute.or_else(|| Some(d.on(base?.date())))
}

/// What a state word means (da-bbsxc): `on` and `start` are true, `off`,
/// `end` and `stop` false, the words the commands are named by. Any other
/// word is no state word.
pub fn state_word(word: &str) -> Option<bool> {
    match word {
        "on" | "start" => Some(true),
        "off" | "end" | "stop" => Some(false),
        _ => None,
    }
}

/// A state's value, read as [`infer_type`] reads any value, with each state
/// word its [`state_word`], alone or as an element of a comma list alike:
/// `change f on,off` is `[true,false]`, as `change f off` is `false`
/// (vividn, 2026-11-15). A quoted word and `str://` stay text, and the
/// bracket form is JSON, read before this.
fn state_value(value: &str) -> Option<Value> {
    let read = |v: &str| state_word(v).map(Value::Bool).or_else(|| infer_type(v));
    let list = (json(value).is_none() && !value.starts_with(STR_MARK))
        .then(|| comma_items(value))
        .flatten();
    match list {
        Some(items) => Some(Value::Array(
            items
                .into_iter()
                .map(|v| read(v).unwrap_or(Value::Null))
                .collect(),
        )),
        None => read(value),
    }
}

/// Port of datum's `inferType`: turn a raw string into the most specific
/// JSON shape we can. JSON is read as datum's relaxed-JSON read it, bare
/// words in brackets and braces included (no dependency for it); values that
/// aren't JSON in that sense or one of the recognized literals fall through unchanged.
pub fn infer_type(value: &str) -> Option<Value> {
    if value.is_empty() {
        return None;
    }

    // The `\.` escape hatch: two literal characters `\` + `.` resolve to
    // the single-char string ".". Matches the TS regex `/^\\.$/`.
    if value == r"\." {
        return Some(Value::String(".".to_string()));
    }

    // `str://` makes what follows a string as typed: `str://off` is «off»,
    // where a bare `off` is a switch's false (da-9e02u). A literal
    // `ref://…` keeps the mark, which is how it is stored (da-s5k2s).
    if let Some(s) = value.strip_prefix(STR_MARK) {
        if !s.starts_with(REF_MARK) {
            return Some(Value::String(s.to_string()));
        }
    }

    if value.eq_ignore_ascii_case("true") {
        return Some(Value::Bool(true));
    }
    if value.eq_ignore_ascii_case("false") {
        return Some(Value::Bool(false));
    }
    if value == "''" || value == "\"\"" {
        return Some(Value::String(String::new()));
    }
    if value.eq_ignore_ascii_case("undefined") {
        return None;
    }
    if value.eq_ignore_ascii_case("null") {
        return Some(Value::Null);
    }
    if value.eq_ignore_ascii_case("nan") {
        return Some(Value::String("NaN".to_string()));
    }
    if value.eq_ignore_ascii_case("infinity") || value.eq_ignore_ascii_case("inf") {
        return Some(Value::String("Infinity".to_string()));
    }
    if value.eq_ignore_ascii_case("-infinity") || value.eq_ignore_ascii_case("-inf") {
        return Some(Value::String("-Infinity".to_string()));
    }

    // JSON, relaxed as v2 read it. A quoted `"ref://…"` is a literal,
    // which stores as `str://ref://…` (da-s5k2s).
    if let Some(v) = json(value) {
        return Some(match v {
            Value::String(s) if s.starts_with(REF_MARK) => Value::String(format!("{STR_MARK}{s}")),
            v => v,
        });
    }

    // A comma makes a list (vividn, 10-07): a leading one marks it
    // (`,Anna` → `["Anna"]`), and one glued to what follows splits
    // (`a,b` → `["a","b"]`, `a,b, c` → `["a","b, c"]`), and a list drops
    // one trailing comma (`a,b,` → `["a","b"]`). A comma before whitespace
    // or at the end of a value that does not split is text (`met Anna,
    // Ben`, `Anna,`, `,`, `,,`); the bracket form, tried above, is the escape hatch.
    if let Some(items) = comma_items(value) {
        return Some(Value::Array(
            items
                .into_iter()
                .map(|v| infer_type(v).unwrap_or(Value::Null))
                .collect(),
        ));
    }

    // `_` between digits separates them, as in JavaScript and Rust:
    // `1_000` → 1000; `_1`, `1_` and `1__0` stay text.
    let b = value.as_bytes();
    let between_digits = |(i, _): (usize, &str)| {
        i > 0 && b[i - 1].is_ascii_digit() && b.get(i + 1).is_some_and(u8::is_ascii_digit)
    };
    if value.contains('_') && value.match_indices('_').all(between_digits) {
        if let Ok(n @ Value::Number(_)) = serde_json::from_str(&value.replace('_', "")) {
            return Some(n);
        }
    }

    Some(Value::String(value.to_string()))
}

/// The one reading of a value's text as JSON, for a data key, a list-typed
/// key and a state alike (da-0d7e1): strict JSON — numbers, arrays,
/// objects, quoted strings — or JSON as v2's relaxed-json read it,
/// single-quoted strings, a trailing comma in brackets, bare words and
/// comments (da-qzfnb, da-igesg, da-2wrzv). Each place's type then checks
/// what it read.
fn json(value: &str) -> Option<Value> {
    serde_json::from_str(value)
        .ok()
        .or_else(|| relaxed_json(value))
}

/// A value that begins with `[` or ends with `]` as [`json`] reads it, for
/// a state, an untyped key and a list-typed key: its elements, or
/// `Some(None)` when the text does not read as a list (`[3d,4]`, `[a,b`,
/// `a,b]`). `None` when it is not in brackets.
fn bracket_list(value: &str) -> Option<Option<Vec<Value>>> {
    (value.starts_with('[') || value.ends_with(']')).then(|| match json(value) {
        Some(Value::Array(a)) => Some(a),
        _ => None,
    })
}

/// A value starting with `[`, `{` or `'` as relaxed-json's `RJSON.parse`
/// read it, its `transform` then JSON: a single-quoted string is
/// double-quoted (`'a,b'` → «a,b»; `\'` is a quote, `"` needs no escape), a
/// comment is whitespace, a comma before `]` or `}` is dropped where a value
/// came before it (`[8,]` → `[8]`; not `[,]` or `[8,,]`), and a bare word, a
/// run of `$a-zA-Z0-9_-+.*?!|&%^/#\` that starts no number and no `true`,
/// `false` or `null`, is a string (`[a, null, 34]` → `["a",null,34]`). With
/// `None` when the result is not JSON (`'unbalanced`, `[3d]`, `[café]`).
fn relaxed_json(value: &str) -> Option<Value> {
    if !value.trim_start().starts_with(['[', '{', '\'']) {
        return None;
    }
    let word = |c: char| c.is_ascii_alphanumeric() || "$_-+.*?!|&%^/#\\".contains(c);
    let (mut out, mut rest) = (String::with_capacity(value.len() + 8), value);
    // The first character of the last token, and where the last comma was
    // written when a token other than `[` or `{` came before it.
    let (mut last, mut comma) = (None, None);
    while let Some(c) = rest.chars().next() {
        let comment = match rest.get(..2) {
            Some("/*") => rest.find("*/").map(|i| i + 2),
            Some("//") => rest.find(['\n', '\r']).map(|i| i + 1),
            _ => None,
        };
        let space = rest.len() - rest.trim_start().len();
        if let Some(n) = comment.or((space > 0).then_some(space)) {
            out.push(' ');
            rest = &rest[n..];
            continue;
        }
        let keyword = ["true", "false", "null"]
            .into_iter()
            .find(|k| rest.starts_with(k));
        let (n, text) = match c {
            '[' | '{' | ']' | '}' | ',' | ':' => (1, c.to_string()),
            '"' | '\'' => quoted(rest)?,
            _ => match keyword.map(str::len).or_else(|| number(rest)) {
                Some(n) => (n, rest[..n].to_string()),
                None => {
                    let n = rest.len() - rest.trim_start_matches(word).len();
                    (
                        n,
                        format!(
                            "\"{}\"",
                            rest.get(..n)
                                .filter(|w| !w.is_empty())?
                                .replace('\\', "\\\\")
                        ),
                    )
                }
            },
        };
        match (c, last, comma) {
            (']' | '}', Some(','), Some(i)) => out.replace_range(i..=i, " "),
            (',', Some(l), _) if l != '[' && l != '{' => comma = Some(out.len()),
            (',', ..) => comma = None,
            _ => {}
        }
        out.push_str(&text);
        last = Some(c);
        rest = &rest[n..];
    }
    serde_json::from_str(&out).ok()
}

/// The string at the head of `s`, in double or single quotes, as its length
/// and as JSON: in single quotes `\'` is a quote and `"` is escaped.
fn quoted(s: &str) -> Option<(usize, String)> {
    let q = s.chars().next()?;
    let mut out = String::from('"');
    let mut chars = s.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        match c {
            _ if c == q => return Some((i + 1, out + "\"")),
            '\\' => match chars.next()?.1 {
                '\'' if q == '\'' => out.push('\''),
                e => out.extend(['\\', e]),
            },
            '"' => out.push_str("\\\""),
            c => out.push(c),
        }
    }
    None
}

/// The length of the number at the head of `s` as relaxed-json lexes one,
/// `-?\d+(\.\d+)?([eE][+-]?\d+)?`.
fn number(s: &str) -> Option<usize> {
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let sign = usize::from(s.starts_with('-'));
    let mut n = sign + Some(digits(&s[sign..])).filter(|&d| d > 0)?;
    if let Some(d) = s[n..].strip_prefix('.').map(digits).filter(|&d| d > 0) {
        n += 1 + d;
    }
    if let Some(e) = s[n..].strip_prefix(['e', 'E']) {
        let sign = usize::from(e.starts_with(['+', '-']));
        let d = digits(&e[sign..]);
        n += if d > 0 { 1 + sign + d } else { 0 };
    }
    Some(n)
}

/// A value in brackets, a state's (`state`, `following_state`, `-l`) or an
/// untyped data key's, read as any value is ([`json`], da-0d7e1):
/// `[calm,steady]` is the states «calm» and «steady», as `["calm","steady"]`
/// is. Text that begins with `[` or ends with `]`, holds a comma and does not
/// read as a list is refused, naming the JSON form: split by the comma rule
/// it would keep its brackets, `["[5pm","6pm]"]`, no value anyone meant and
/// one that hides a sentinel from da-z9efl's refusal (da-cktfm, da-kbdlg).
/// `None` for a value not in brackets, or one with no comma, a value as typed.
pub fn bracket_value(key: &str, value: &str) -> Option<Result<Value>> {
    // Any comma: a switch splits `[a, b]` too, where the comma rule would not.
    match bracket_list(value)? {
        Some(items) => Some(Ok(Value::Array(items))),
        None if !value.contains(',') => None,
        None => {
            let items: Vec<&str> = value
                .trim_matches(['[', ']'])
                .split(',')
                .map(str::trim)
                .collect();
            Some(Err(ParseError::WrongType {
                key: key.to_string(),
                ty: "list",
                value: value.to_string(),
                hint: format!(
                    ": the bracket form is JSON: {}, or write {}",
                    Value::from(items.clone()),
                    items.join(",")
                ),
            }))
        }
    }
}

/// The items of a comma list, or `None` when `value` is not one: split
/// after a leading comma and at every comma followed by something other
/// than whitespace, then drop one trailing comma from the last item.
pub fn comma_items(value: &str) -> Option<Vec<&str>> {
    // Nothing but commas has nothing to list: `,` and `,,` are text.
    if value.bytes().all(|b| b == b',') {
        return None;
    }
    let marked = value.strip_prefix(',');
    let rest = marked.unwrap_or(value);
    let mut items = Vec::new();
    let mut start = 0;
    for (i, _) in rest.match_indices(',') {
        if rest[i + 1..].starts_with(|c: char| !c.is_whitespace()) {
            items.push(&rest[start..i]);
            start = i + 1;
        }
    }
    if items.is_empty() && marked.is_none() {
        return None;
    }
    let last = &rest[start..];
    items.push(last.strip_suffix(',').unwrap_or(last));
    Some(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeMap;

    /// da-job98: a `*_time` value naming a wall time a fall-back night
    /// repeats — 02:30 on 2026-10-25 in Europe/Berlin, 00:30Z and 01:30Z —
    /// is refused naming both, unless the answers say which; with no
    /// answers at all, the first, as before.
    #[test]
    fn a_repeated_wall_time_is_the_answers_to_say() {
        let base = DatumTime::from_utc_and_tz(
            "2026-10-25T10:00:00Z".parse::<jiff::Timestamp>().unwrap(),
            "Europe/Berlin",
        )
        .unwrap();
        let read = |later: Option<&BTreeMap<String, bool>>| {
            let compat = Compat {
                base: Some(&base),
                later,
                ..Compat::default()
            };
            infer_typed_value("wake_time", "02:30", false, compat).map(|v| {
                DatumTime::from_v2_json(&v.unwrap())
                    .unwrap()
                    .utc()
                    .to_rfc3339()
            })
        };
        let first = "2026-10-25T00:30:00+00:00".to_string();
        let second = "2026-10-25T01:30:00+00:00".to_string();
        let Err(ParseError::RepeatedTime(asked)) = read(Some(&BTreeMap::new())) else {
            panic!("an unanswered repeated wall time is refused");
        };
        assert_eq!(
            asked.options(),
            [
                "wake_time=2026-10-25T02:30:00+02:00",
                "wake_time=2026-10-25T02:30:00+01:00"
            ]
        );
        let answered = |later| BTreeMap::from([("wake_time".to_string(), later)]);
        assert_eq!(read(Some(&answered(true))), Ok(second));
        assert_eq!(read(Some(&answered(false))), Ok(first.clone()));
        assert_eq!(read(None), Ok(first));
        // A time the night does not repeat asks nothing.
        let compat = Compat {
            base: Some(&base),
            later: Some(&BTreeMap::new()),
            ..Compat::default()
        };
        assert!(infer_typed_value("wake_time", "03:30", false, compat).is_ok());
    }

    #[test]
    fn infer_type_empty_is_undefined() {
        assert_eq!(infer_type(""), None);
    }

    #[test]
    fn infer_type_dot_escape_returns_dot_string() {
        assert_eq!(infer_type(r"\."), Some(Value::String(".".to_string())));
    }

    #[test]
    fn infer_type_booleans() {
        assert_eq!(infer_type("true"), Some(Value::Bool(true)));
        assert_eq!(infer_type("False"), Some(Value::Bool(false)));
    }

    #[test]
    fn infer_type_number() {
        assert_eq!(infer_type("42"), Some(json!(42)));
        assert_eq!(infer_type("3.5"), Some(json!(3.5)));
    }

    /// The double a person typed is the double we keep — not the one a
    /// digit short (da-uru7). `0.23633156966490299` is the shortest
    /// round-trip spelling of its double; serde_json's default parser
    /// lands one ULP away on mantissas this long, so the workspace turns
    /// on its `float_roundtrip` feature. This test is what notices if
    /// that feature is ever dropped.
    #[test]
    fn infer_type_keeps_the_exact_double() {
        for spelling in ["0.23633156966490299", "0.6666666666666666", "1e-320"] {
            let want: f64 = spelling.parse().unwrap();
            let got = match infer_type(spelling) {
                Some(Value::Number(n)) => n.as_f64().unwrap(),
                other => panic!("{spelling}: expected a number, got {other:?}"),
            };
            assert_eq!(
                got.to_bits(),
                want.to_bits(),
                "{spelling} inferred as {got}, a different double"
            );
        }
    }

    #[test]
    fn infer_type_arrays_and_objects() {
        assert_eq!(infer_type("[1,2,3]"), Some(json!([1, 2, 3])));
        assert_eq!(infer_type(r#"{"a":1}"#), Some(json!({"a": 1})));
    }

    /// The comma rule (da-fwsre, vividn 10-07): a glued comma splits, a
    /// leading one marks a list, comma + space and an edge or lone comma
    /// at the end are text, and the bracket form is the escape hatch.
    #[test]
    fn infer_type_comma_lists() {
        for (typed, want) in [
            ("a,b", json!(["a", "b"])),
            ("3,5", json!([3, 5])),
            ("a,1,true", json!(["a", 1, true])),
            ("met Anna, Ben", json!("met Anna, Ben")),
            (",Anna", json!(["Anna"])),
            (",a,b", json!(["a", "b"])),
            ("Anna,", json!("Anna,")),
            (",", json!(",")),
            ("[]", json!([])),
            (r#"["a", " b"]"#, json!(["a", " b"])),
            ("[3,5]", json!([3, 5])),
            (r#""a,b""#, json!("a,b")),
            // Only the glued comma splits; the item keeps its `, `.
            ("a,b, c", json!(["a", "b, c"])),
            // A list drops one trailing comma (vividn, 14:57); a word keeps it.
            ("a,b,", json!(["a", "b"])),
            ("3,5,", json!([3, 5])),
            (",tag1,", json!(["tag1"])),
            (",work,home,", json!(["work", "home"])),
            // Nothing but commas is text (vividn, 17:22).
            (",,", json!(",,")),
            (",,,", json!(",,,")),
            ("a,,", json!(["a", null])),
            // An empty item between glued commas is a null, as before.
            ("a,,b", json!(["a", null, "b"])),
            ("1_000,2", json!([1000, 2])),
        ] {
            assert_eq!(infer_type(typed), Some(want), "{typed}");
        }
    }

    /// `_` separates digits, as in JavaScript and Rust, and only digits.
    #[test]
    fn infer_type_digit_separators() {
        for (typed, want) in [
            ("1_000", json!(1000)),
            ("1_000.5", json!(1000.5)),
            ("-1_000_000", json!(-1_000_000)),
            ("_1", json!("_1")),
            ("1_", json!("1_")),
            ("1__000", json!("1__000")),
            ("1_.5", json!("1_.5")),
            ("a_1", json!("a_1")),
            ("1_a", json!("1_a")),
        ] {
            assert_eq!(infer_type(typed), Some(want), "{typed}");
        }
    }

    /// A stored list fits its list type when every element fits its
    /// element type (da-jhi0x); a lone value is not a list.
    #[test]
    fn a_list_fits_by_its_elements() {
        assert!(KeyType::NumberList.fits(&json!([8, 6])));
        assert!(KeyType::NumberList.fits(&json!([])));
        assert!(!KeyType::NumberList.fits(&json!(8)));
        assert!(!KeyType::NumberList.fits(&json!(["8"])));
        assert!(KeyType::StringList.fits(&json!(["a"])));
        assert!(!KeyType::BoolList.fits(&json!([true, "x"])));
        assert!(KeyType::RefList.fits(&json!(["issue:a"])));
        assert!(!KeyType::RefList.fits(&json!([1])));
    }

    #[test]
    fn infer_type_falls_back_to_string() {
        assert_eq!(infer_type("hello"), Some(Value::String("hello".into())));
    }

    /// da-s5k2s: `ref://x` is stored as typed; both literal spellings store
    /// `str://ref://x`; a quoted plain string is untouched.
    #[test]
    fn infer_type_ref_marker_and_its_literal() {
        assert_eq!(infer_type("ref://a:b"), Some(json!("ref://a:b")));
        assert_eq!(
            infer_type("str://ref://a:b"),
            Some(json!("str://ref://a:b"))
        );
        assert_eq!(infer_type(r#""ref://a:b""#), Some(json!("str://ref://a:b")));
        assert_eq!(infer_type(r#""a:b""#), Some(json!("a:b")));
        assert_eq!(
            infer_type(r#",ref://a:b,"ref://c:d","#),
            Some(json!(["ref://a:b", "str://ref://c:d"]))
        );
    }

    /// da-9e02u: `str://` makes what follows a string as typed, whatever
    /// it would otherwise read as; `str://ref://…` keeps its mark.
    #[test]
    fn infer_type_str_mark_is_a_literal_string() {
        for (typed, want) in [
            ("str://off", json!("off")),
            ("str://true", json!("true")),
            ("str://5", json!("5")),
            ("str://a,b", json!("a,b")),
            ("str://", json!("")),
            ("str://ref://a:b", json!("str://ref://a:b")),
        ] {
            assert_eq!(infer_type(typed), Some(want), "{typed}");
        }
    }

    /// da-qzfnb: a single-quoted string means what the double-quoted one
    /// does, as v2's relaxed-json read it, inside brackets too; a lone or
    /// unbalanced `'` is text.
    #[test]
    fn infer_type_single_quoted_strings() {
        for (typed, want) in [
            ("'a,b'", json!("a,b")),
            ("'5'", json!("5")),
            ("',,'", json!(",,")),
            (r"'it\'s'", json!("it's")),
            (r#"'say "hi"'"#, json!("say \"hi\"")),
            (r"'a\nb'", json!("a\nb")),
            ("['a', 'b']", json!(["a", "b"])),
            ("{'k': 'v'}", json!({"k": "v"})),
            (r#"['it"s', "it's"]"#, json!(["it\"s", "it's"])),
            ("'ref://a:b'", json!("str://ref://a:b")),
            ("'unbalanced", json!("'unbalanced")),
            ("'", json!("'")),
            ("it's", json!("it's")),
        ] {
            assert_eq!(infer_type(typed), Some(want), "{typed}");
        }
    }

    /// da-igesg: a trailing comma inside brackets is dropped, as relaxed-json
    /// and JSON5 read it, for every key; a comma standing alone is not one,
    /// and the value falls through to the comma rule.
    #[test]
    fn infer_type_trailing_comma_in_brackets() {
        for (typed, want) in [
            ("[8,]", json!([8])),
            ("[8, 6 , ]", json!([8, 6])),
            ("['a',]", json!(["a"])),
            (r#"{"k": 1,}"#, json!({"k": 1})),
            (r#"[["a",],]"#, json!([["a"]])),
            (r#"["a,]"]"#, json!(["a,]"])),
            ("[,]", json!(["[", "]"])),
            ("[8,,]", json!(["[8", null, "]"])),
            ("[a,b]", json!(["a", "b"])),
        ] {
            assert_eq!(infer_type(typed), Some(want), "{typed}");
        }
    }

    /// da-2wrzv: a bracket or brace value that isn't strict JSON is read as
    /// v2's relaxed-json read it, bare words as strings, each case of v2's
    /// `inferType.test.ts`; what it cannot read either stays as before.
    #[test]
    fn infer_type_bare_words_in_brackets() {
        for (typed, want) in [
            ("[3, 4, 5]", json!([3, 4, 5])),
            ("[a, b ,c]", json!(["a", "b", "c"])),
            ("[calm,steady]", json!(["calm", "steady"])),
            (r#"["calm","steady"]"#, json!(["calm", "steady"])),
            (
                "[a, 3, [mixed, [2], nested]]",
                json!(["a", 3, ["mixed", [2], "nested"]]),
            ),
            ("[a, null, 34]", json!(["a", null, 34])),
            ("{a: bcd, d: 3}", json!({"a": "bcd", "d": 3})),
            (
                "{turtles: {all: {the: {way: down}}}}",
                json!({"turtles": {"all": {"the": {"way": "down"}}}}),
            ),
            (
                "{flat: {earth: [or, 1, turtle, shell]}}",
                json!({"flat": {"earth": ["or", 1, "turtle", "shell"]}}),
            ),
            ("[a,]", json!(["a"])),
            (
                "[-x, +1, a.b, c\\d, 1.5e3]",
                json!(["-x", "+1", "a.b", "c\\d", 1500.0]),
            ),
            ("[a /* note */, b]", json!(["a", "b"])),
            ("[a]", json!(["a"])),
            (
                "{what: even is this)) ]}",
                json!("{what: even is this)) ]}"),
            ),
            ("NAN/null", json!("NAN/null")),
            ("[3d]", json!("[3d]")),
            ("[nullable]", json!("[nullable]")),
            ("[café]", json!("[café]")),
            ("[5pm, 6pm]", json!("[5pm, 6pm]")),
        ] {
            assert_eq!(infer_type(typed), Some(want), "{typed}");
        }
    }

    /// da-0d7e1: a data key, a list-typed key and a state read a bracket
    /// value one way, bare words and all, and each type checks what it
    /// read; text that does not read as a list is refused by a list key and
    /// a state rather than split into fragments.
    #[test]
    fn a_bracket_value_reads_one_way_for_every_key() {
        let list = |ty, v| coerce_list(ty, v, Compat::default());
        for v in ["[a,b]", "['a','b',]", r#"["a","b"]"#, "[a, /* c */ b]"] {
            assert_eq!(infer_type(v), Some(json!(["a", "b"])), "{v}");
            assert_eq!(
                list(KeyType::StringList, v),
                Ok(vec![json!("a"), json!("b")])
            );
            assert_eq!(
                bracket_value("state", v).unwrap().unwrap(),
                json!(["a", "b"])
            );
        }
        assert_eq!(
            list(KeyType::NumberList, "[3,x]"),
            Err(r#": element 2 "x" is not a number"#.to_string())
        );
        assert!(list(KeyType::NumberList, "[3d,4]").is_err());
        assert!(bracket_value("state", "[5pm,6pm]").unwrap().is_err());
        assert!(bracket_value("state", "[5pm]").is_none());
        assert!(bracket_value("state", "a,b").is_none());
        assert!(bracket_value("state", "a,b]").unwrap().is_err());
        assert!(bracket_value("state", "'a,b]'").is_none());
    }

    /// da-zv7qy: a quoted string on a list-typed key is one element, read
    /// as an untyped key reads it, never split with its quotes kept.
    #[test]
    fn a_quoted_value_is_one_list_element() {
        let list = |ty, v| coerce_list(ty, v, Compat::default());
        for v in ["'a,b'", r#""a,b""#] {
            assert_eq!(infer_type(v), Some(json!("a,b")), "{v}");
            assert_eq!(list(KeyType::StringList, v), Ok(vec![json!("a,b")]), "{v}");
        }
        assert_eq!(list(KeyType::NumberList, "'8'"), Ok(vec![json!(8)]));
        assert_eq!(
            list(KeyType::StringList, "'a,b"),
            Ok(vec![json!("'a"), json!("b")])
        );
    }

    #[test]
    fn infer_type_quoted_empty_string() {
        assert_eq!(infer_type("''"), Some(Value::String(String::new())));
        assert_eq!(infer_type("\"\""), Some(Value::String(String::new())));
    }

    /// Digits followed by letters are a string, stored as typed — there
    /// is no number+unit inference (da-jh7io).
    #[test]
    fn digits_then_letters_stay_a_string() {
        for typed in [
            "4th", "5pm", "2x", "16gb", "3d", "6orhg", "75.2kg", "8291251c",
        ] {
            assert_eq!(infer_type(typed), Some(Value::String(typed.into())));
        }
    }
}
