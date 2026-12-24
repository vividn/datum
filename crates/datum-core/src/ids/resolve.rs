//! QuickId resolution — generalized `<pattern> → Entry` lookup.
//!
//! The original datum CLI accepted a handful of short-forms wherever a
//! user needed to name an entry: a short hid prefix, a full slug, and the
//! underscore shorthands. This module brings that surface to the Rust
//! port, plus slug wildcards for batch commands.
//!
//! ## Supported patterns
//!
//! | Pattern             | Meaning                                     |
//! |---------------------|---------------------------------------------|
//! | `ab3d…` (any hid)   | Exact hid match (full or unique prefix).    |
//! | `mood:2024-…`       | Exact slug match (full or unique prefix).   |
//! | `_`                 | Most recent live entry not in the future.   |
//! | `__` … `_____…`     | 2nd / 3rd / Nth most-recent (count of `_`). |
//! | `_4`, `_10`, …      | Nth most-recent (single `_` + decimal).     |
//! | `_+1`, `_+2`, …     | Nth entry in the future, nearest first.     |
//! | `_2-_10`, `_+1-_+3` | Every entry in that run of ordinals.        |
//! | `<field>:_`         | Most recent live entry for `<field>`.       |
//! | `<field>:__`, `_4`  | Field-scoped Nth most-recent (or `_+N`).    |
//! | `<field>:<state>:_` | Same, among its entries in `<state>`.       |
//!
//! The past ordinals count entries at or before the moment the command
//! runs, and `_+N` the ones after it (da-xxmhn), each by the listing's
//! `at ?? create_time`.
//! | `book:gol*`         | Slug wildcard. `*` → any chars, `?` → one.  |
//!
//! Exact hid/slug matches always beat every other rule, so typing a full
//! slug never gets "stolen" by a wildcard or prefix that would otherwise
//! match it.
//!
//! ## Resolver variants
//!
//! - [`resolve_quickid`] returns every match (used by batch commands
//!   landing in S3).
//! - [`resolve_quickid_single`] enforces exactly-one-match, returning
//!   [`DatumError::AmbiguousPrefix`] with candidate slugs/hids when the
//!   pattern is ambiguous and [`DatumError::NotFound`] when nothing
//!   matches.
//!
//! Both variants only consider live (non-tombstoned) entries. Tombstone
//! fallback for commands like `undo` / `history` stays in the command
//! layer's wrapper.

use std::collections::HashMap;

use rusqlite::{params, OptionalExtension};

use crate::db::{is_meta_field, row_to_entry_public, Db, NOT_META_FIELD_SQL};
use crate::entry::Entry;
use crate::error::{DatumError, PrefixCandidate, Result};
use crate::ids::{Hid, QUICK_ORDINAL_CAP};
use crate::last_docs::{get_last_docs, within_protection_window, PROTECTION_WINDOW_MINUTES};
use crate::state::states_share_element;

/// `_LAST` — resolves to whatever hids the last-accessed pointer holds,
/// no time guard.
pub const LAST_TOKEN: &str = "_LAST";
/// `_LAST_WITH_PROTECTION` — same as `_LAST`, but refuses if the
/// pointer is older than [`PROTECTION_WINDOW_MINUTES`].
pub const LAST_WITH_PROTECTION_TOKEN: &str = "_LAST_WITH_PROTECTION";
/// `_UNDO` — the entries of the command a bare `undo` reverts next, the
/// undo stack's cursor (da-z0zh3). Moved only by writes, where `_LAST` moves
/// with reads too, so the two differ exactly after a `get`.
pub const UNDO_TOKEN: &str = "_UNDO";

/// Maximum number of candidates surfaced on an ambiguous resolution.
const AMBIGUOUS_CANDIDATE_CAP: usize = 16;

/// A row's quick id: `_N`, the Nth entry at or before now counting back,
/// or `_+N`, the Nth after now counting forward (da-xxmhn; vividn,
/// 2026-11-04: «the _,_1,_2 quick ids should apply to past entries. Let's
/// add _+1 and _+2... quick ids for entries in the future»).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct QuickRef {
    pub future: bool,
    pub n: usize,
}

impl std::fmt::Display for QuickRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sign = if self.future { "+" } else { "" };
        write!(f, "_{sign}{}", self.n)
    }
}

/// The side of now an ordinal counts on, and the order it counts in: by
/// the listing's own `at ?? create_time` (da-2vgj1), so a timeless row
/// counts at its create time as `tail` lists it there; the past newest
/// first, the future nearest first. `now` is the number of the query's
/// parameter holding [`now`]. Shared by the resolvers below and by
/// [`quick_ordinals`], so what `tail` displays and what `_N` resolves to
/// can't drift apart. Both skip the meta fields' entries (specs, layouts,
/// aliases, views, commands, index definitions — da-lc26c) unless the field
/// is named.
fn nth_order(future: bool, now: usize) -> String {
    if future {
        format!("AND COALESCE(at, create_time) > ?{now} ORDER BY COALESCE(at, create_time), slug")
    } else {
        format!(
            "AND COALESCE(at, create_time) <= ?{now} \
             ORDER BY COALESCE(at, create_time) DESC, slug DESC"
        )
    }
}

/// Now, by the clock a test may freeze, spelled as the `at` and
/// `create_time` columns are, so the two compare as text.
fn now() -> String {
    crate::time::DatumTime::now().utc().to_rfc3339()
}

/// Resolve a quickId pattern to zero or more live entries.
///
/// Precedence:
/// 1. Underscore shorthands (`_`, `__`, `_4`, the `_2-_10` range, and
///    the `<field>:` variants of each).
/// 2. Exact slug or hid match.
/// 3. `<field>:<state>:_` and its ordinals and ranges.
/// 4. Slug wildcard expansion (when the pattern contains `*` or `?`).
/// 5. Hid/slug prefix match (the pre-existing C3 behaviour).
///
/// An empty vector is returned when the pattern is syntactically valid
/// but has no matches, except for the state-scoped form, which errors with
/// [`DatumError::NoEntryInState`] so no tombstone fallback rewrites it.
///
/// Callers that need a scalar result should use [`resolve_quickid_single`]
/// instead — it converts the 0/>1 cases into
/// the appropriate [`DatumError`] variants.
pub fn resolve_quickid(db: &Db, pattern: &str) -> Result<Vec<Entry>> {
    // `_LAST` / `_LAST_WITH_PROTECTION` — expand to the last-accessed
    // pointer's hids. Tombstoned hids are silently dropped so the
    // resolver stays live-only; a follow-up `undo` can target them by
    // explicit hid/slug if needed.
    if pattern == LAST_TOKEN || pattern == LAST_WITH_PROTECTION_TOKEN {
        let Some(reference) = get_last_docs(db)? else {
            return Err(DatumError::NoLastDocsRef);
        };
        if pattern == LAST_WITH_PROTECTION_TOKEN
            && !within_protection_window(reference.time, crate::time::system_timestamp())
        {
            return Err(DatumError::LastDocsTooOld {
                minutes: PROTECTION_WINDOW_MINUTES,
            });
        }
        let mut out = Vec::with_capacity(reference.hids.len());
        for hid in &reference.hids {
            if let Some(entry) = exact_live_match(db, hid)? {
                out.push(entry);
            }
        }
        if out.is_empty() && !reference.hids.is_empty() {
            return Err(DatumError::LastDocsGone);
        }
        return Ok(out);
    }

    if pattern == UNDO_TOKEN {
        let action = crate::undo_log::cursor(db.conn())?;
        let mut out = Vec::new();
        for member in action.iter().flat_map(|a| &a.members) {
            if let Some(entry) = exact_live_match(db, &member.hid)? {
                out.push(entry);
            }
        }
        return Ok(out);
    }

    // `<field>:__…` / `<field>:_<digits>` / `<field>:_+<digits>` /
    // `<field>:_A-_B` — Nth entry (or run of them) within a single field. Checked
    // before the bare-underscore path so a pattern with a colon never
    // falls into the global-Nth branch.
    if let Some(idx) = pattern.find(':') {
        let field = &pattern[..idx];
        let suffix = &pattern[idx + 1..];
        if !field.is_empty() {
            if let Some((future, from, to)) = parse_underscore_span(suffix) {
                return live_entry_range(db, Some(field), future, from, to);
            }
        }
    }

    // Bare `__…` / `_<digits>` / `_+<digits>` / `_A-_B` — Nth entry (or
    // run of them) across every field. `_LAST` already handled above so it
    // never reaches here.
    if let Some((future, from, to)) = parse_underscore_span(pattern) {
        return live_entry_range(db, None, future, from, to);
    }

    // Exact match always wins. Using the live-only `get_entry` here keeps
    // tombstoned rows out of the resolution surface by design.
    if let Some(entry) = exact_live_match(db, pattern)? {
        return Ok(vec![entry]);
    }

    // `<field>:<state>:_` and its `__` / `_N` / `_A-_B` — the field's
    // spans, counting only the entries whose state is, or in a parallel
    // state includes, `<state>` (da-jloyq). After the exact match, so a slug
    // spelled the same still wins.
    if let Some((field, state, future, from, to)) = parse_state_scoped(pattern) {
        return state_entry_range(db, pattern, field, state, future, from, to);
    }

    // Slug wildcard expansion.
    if contains_wildcard(pattern) {
        return wildcard_match(db, pattern);
    }

    // Fallback: the existing C3 prefix matcher. `resolve_prefix` returns
    // `NotFound` on zero matches and `AmbiguousPrefix` on many; we keep
    // its behaviour on the many-case but convert `NotFound` to an empty
    // vector so callers can layer their own fallbacks.
    match db.resolve_prefix(pattern) {
        Ok(entry) => Ok(vec![entry]),
        Err(DatumError::NotFound(_)) => Ok(vec![]),
        Err(other) => Err(other),
    }
}

/// Resolve a quickId pattern to every live match, expanding an ambiguous
/// prefix instead of erroring.
///
/// Behaves exactly like [`resolve_quickid`] except for the prefix-fallback
/// case: where [`resolve_quickid`] surfaces [`DatumError::AmbiguousPrefix`]
/// when a bare prefix matches many entries, this returns all of them. Used
/// by the read-only `get` command, which renders every match rather than
/// asking the user to type a discriminating prefix. Mutating commands keep
/// [`resolve_quickid`]'s fail-on-ambiguous behaviour as their
/// disambiguation UX.
pub fn resolve_quickid_all(db: &Db, pattern: &str) -> Result<Vec<Entry>> {
    match resolve_quickid(db, pattern) {
        // AmbiguousPrefix can only originate from the prefix fallback, whose
        // `prefix` field equals `pattern`; re-running the all-matches query
        // reproduces exactly that match set.
        Err(DatumError::AmbiguousPrefix { prefix, .. }) => db.resolve_prefix_all(&prefix),
        other => other,
    }
}

/// Resolve a quickId pattern to exactly one live entry.
///
/// Errors:
/// - [`DatumError::NotFound`] when no match is found.
/// - [`DatumError::AmbiguousPrefix`] when the pattern matches multiple
///   entries. The candidates list is capped at
///   [`AMBIGUOUS_CANDIDATE_CAP`].
pub fn resolve_quickid_single(db: &Db, pattern: &str) -> Result<Entry> {
    let mut matches = resolve_quickid(db, pattern)?;
    match matches.len() {
        0 => Err(DatumError::NotFound(pattern.to_string())),
        1 => Ok(matches.pop().unwrap()),
        _ => {
            let candidates = matches
                .iter()
                .take(AMBIGUOUS_CANDIDATE_CAP)
                .map(|e| PrefixCandidate {
                    slug: e.slug.clone(),
                    hid: e.hid.clone(),
                })
                .collect();
            Err(DatumError::AmbiguousPrefix {
                prefix: pattern.to_string(),
                candidates,
            })
        }
    }
}

fn exact_live_match(db: &Db, pattern: &str) -> Result<Option<Entry>> {
    db.conn()
        .query_row(
            "SELECT * FROM entries
             WHERE (slug = ?1 OR hid = ?1) AND deleted_at IS NULL
               AND (superseded_by IS NULL OR hid = ?1)
             LIMIT 1",
            params![pattern],
            row_to_entry_public,
        )
        .optional()
        .map_err(DatumError::Db)
}

/// Parse an underscore-shorthand ordinal (1-indexed).
///
/// Accepted forms:
/// - All underscores (`_`, `__`, `___`, …): ordinal = number of `_`.
/// - Single leading underscore + decimal digits (`_4`, `_10`, …):
///   ordinal = parsed integer (must be ≥ 1).
///
/// Anything else (including `_LAST`, `__5`, the empty string, or
/// patterns missing a leading underscore) returns `None`.
///
/// `pub` because the switch-state back-resolver (`_` / `__` / `_n` as a
/// previous-state selector, da-state-back) reuses the same ordinal
/// grammar — one parse, two id-spaces (entries and states).
pub fn parse_underscore_ordinal(s: &str) -> Option<usize> {
    if !s.starts_with('_') {
        return None;
    }
    if s.bytes().all(|b| b == b'_') {
        return Some(s.len());
    }
    let rest = &s[1..];
    if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
        let n: usize = rest.parse().ok()?;
        if n >= 1 {
            return Some(n);
        }
    }
    None
}

/// A past ordinal ([`parse_underscore_ordinal`]) or a future one, `_+N`
/// with N ≥ 1 in decimal digits (da-xxmhn).
fn parse_quick_ref(s: &str) -> Option<QuickRef> {
    if let Some(n) = parse_underscore_ordinal(s) {
        return Some(QuickRef { future: false, n });
    }
    let digits = s.strip_prefix("_+")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: usize = digits.parse().ok()?;
    (n >= 1).then_some(QuickRef { future: true, n })
}

/// Parse an underscore-shorthand *range* (`_2-_10`, `_+1-_+3`) into an
/// inclusive ordinal span on one side of now (da-6n25).
///
/// Both endpoints use the grammar of [`parse_quick_ref`], so `_2-_10`,
/// `__-__________` and `_2-__________` all name the same run; a range
/// across now (`_2-_+1`) is none. The endpoints are normalized ascending:
/// `_10-_2` names that same run, because "everything between these two
/// rows" is what the user means whichever end they type first.
///
/// Returns `None` unless the whole pattern is exactly two ordinals joined
/// by one `-`, so slugs carrying dashes (`mood:2024-03-16T09:15Z`) and
/// half-written ranges (`_2-`) fall through to the matchers below.
fn parse_underscore_range(s: &str) -> Option<(bool, usize, usize)> {
    let (lo, hi) = s.split_once('-')?;
    let a = parse_quick_ref(lo)?;
    let b = parse_quick_ref(hi)?;
    (a.future == b.future).then_some((a.future, a.n.min(b.n), a.n.max(b.n)))
}

/// A lone ordinal and a range are the same shape — a span of the recency
/// ordering on one side of now — so the resolver parses them together and
/// runs one query.
fn parse_underscore_span(s: &str) -> Option<(bool, usize, usize)> {
    parse_quick_ref(s)
        .map(|r| (r.future, r.n, r.n))
        .or_else(|| parse_underscore_range(s))
}

/// Live entries whose ordinals on one side of now fall in the inclusive
/// `from..=to` span, nearest now first, optionally scoped to one field.
///
/// A span running past the end of the store yields the rows that do
/// exist rather than failing: `_8-_20` on a twelve-entry store is five
/// entries, and the batch commands print every row they touch.
fn live_entry_range(
    db: &Db,
    field: Option<&str>,
    future: bool,
    from: usize,
    to: usize,
) -> Result<Vec<Entry>> {
    let offset = from.saturating_sub(1) as i64;
    let limit = (to.saturating_sub(from) as i64).saturating_add(1);
    let mut stmt = db.conn().prepare(&format!(
        "SELECT * FROM entries
         WHERE deleted_at IS NULL AND superseded_by IS NULL
           AND (?1 IS NULL AND {NOT_META_FIELD_SQL} OR field = ?1)
         {} LIMIT ?2 OFFSET ?3",
        nth_order(future, 4)
    ))?;
    let rows = stmt.query_map(params![field, limit, offset, now()], row_to_entry_public)?;
    rows.map(|r| r.map_err(DatumError::Db)).collect()
}

/// `<field>:<state>:<span>`. The state is everything between the first `:`
/// and the last, so a slug state reads whole: `media:book:gatsby:_`.
fn parse_state_scoped(pattern: &str) -> Option<(&str, &str, bool, usize, usize)> {
    let (field, rest) = pattern.split_once(':')?;
    let (state, span) = rest.rsplit_once(':')?;
    if field.is_empty() || state.is_empty() {
        return None;
    }
    let (future, from, to) = parse_underscore_span(span)?;
    Some((field, state, future, from, to))
}

/// [`live_entry_range`] over `field`'s entries whose state shares an element
/// with `state`, read as a typed state is (`3` is a number; `undefined`,
/// which types as nothing, is the string). Nothing in the
/// span is an error naming the field, the state and how many there are.
fn state_entry_range(
    db: &Db,
    pattern: &str,
    field: &str,
    state: &str,
    future: bool,
    from: usize,
    to: usize,
) -> Result<Vec<Entry>> {
    let wanted = datum_parse::input::infer_type(state)
        .unwrap_or_else(|| serde_json::Value::String(state.to_string()));
    // No meta filter: the field is named, and a named field's meta entries
    // count, as in `live_entry_range` (`spec:_` is the newest spec).
    let mut stmt = db.conn().prepare(&format!(
        "SELECT * FROM entries
         WHERE deleted_at IS NULL AND superseded_by IS NULL AND field = ?1
         {}",
        nth_order(future, 2)
    ))?;
    let mut rows = stmt.query(params![field, now()])?;
    let (mut seen, mut out) = (0, Vec::new());
    while seen < to {
        let Some(row) = rows.next()? else { break };
        let entry = row_to_entry_public(row)?;
        if !entry
            .state
            .as_ref()
            .is_some_and(|s| states_share_element(s, &wanted))
        {
            continue;
        }
        seen += 1;
        if seen >= from {
            out.push(entry);
        }
    }
    if out.is_empty() {
        return Err(DatumError::NoEntryInState {
            pattern: pattern.to_string(),
            field: field.to_string(),
            state: state.to_string(),
            count: seen,
        });
    }
    Ok(out)
}

/// Hid → quick id for the [`QUICK_ORDINAL_CAP`] most recent live entries
/// at or before now (`_N`) and the as many nearest after it (`_+N`).
///
/// The `_N` shorthands resolve but were invisible: nothing told the user
/// that the row in front of them is the one `_3` names. The listing
/// surfaces (`tail`, `head`, `grep`) call this once per batch and label
/// the rows they recognise; a row outside the map has no short form worth
/// showing and is referenced by its hid.
///
/// One query a side, the same as [`live_entry_range`]'s, so a printed `_3` is
/// the row `_3` resolves to — ordinals are global and count every live
/// entry, including the ones the caller's own filters hide, so a filtered
/// listing shows gaps rather than a renumbered 1..n that wouldn't resolve.
///
/// The `entries_hybrid` partial index covers this exact ordering, so the
/// scan stops after [`QUICK_ORDINAL_CAP`] rows a side.
pub fn quick_ordinals(db: &Db) -> Result<HashMap<Hid, QuickRef>> {
    let now = now();
    let mut out = HashMap::new();
    for future in [false, true] {
        let mut stmt = db.conn().prepare(&format!(
            "SELECT hid FROM entries WHERE deleted_at IS NULL AND superseded_by IS NULL \
               AND {NOT_META_FIELD_SQL} {} LIMIT {QUICK_ORDINAL_CAP}",
            nth_order(future, 1)
        ))?;
        let rows = stmt.query_map([&now], |r| r.get::<_, String>(0))?;
        for (i, hid) in rows.enumerate() {
            let n = i + 1;
            out.insert(Hid(hid.map_err(DatumError::Db)?), QuickRef { future, n });
        }
    }
    Ok(out)
}

/// Does the pattern contain a wildcard (`*` or `?`)?
pub fn contains_wildcard(pattern: &str) -> bool {
    pattern.contains('*') || pattern.contains('?')
}

/// Translate a user-supplied glob into a SQL `LIKE` pattern.
///
/// - `*` → `%` (zero or more characters)
/// - `?` → `_` (exactly one character)
/// - Literal `%`, `_`, and `\` in the input are escaped with `\`.
///
/// Pair the returned pattern with `ESCAPE '\\'` in the query.
fn glob_to_like(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len() + 1);
    for ch in pattern.chars() {
        match ch {
            '*' => out.push('%'),
            '?' => out.push('_'),
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            other => out.push(other),
        }
    }
    out
}

/// Skips the meta fields' entries (da-lc26c) unless the pattern names one
/// before its `:` (`spec:*`, `alias:w*`) — so `del 'c*'` for coffee never
/// reaches a kit's `command:` (da-wh6t9).
fn wildcard_match(db: &Db, pattern: &str) -> Result<Vec<Entry>> {
    let like = glob_to_like(pattern);
    let not_meta = match pattern.split_once(':') {
        Some((field, _)) if is_meta_field(field) => String::new(),
        _ => format!("AND {NOT_META_FIELD_SQL}"),
    };
    let mut stmt = db.conn().prepare(&format!(
        "SELECT * FROM entries
         WHERE (slug LIKE ?1 ESCAPE '\\' OR hid LIKE ?1 ESCAPE '\\')
           AND deleted_at IS NULL
           AND (superseded_by IS NULL OR hid LIKE ?1 ESCAPE '\\')
           {not_meta}
         ORDER BY at ASC,
                  slug ASC"
    ))?;
    let rows = stmt.query_map(params![like], row_to_entry_public)?;
    rows.map(|r| r.map_err(DatumError::Db)).collect()
}

#[cfg(test)]
mod tests {
    //! End-to-end tests for the underscore-shorthand quickId family.
    //!
    //! Every resolution test below runs the real SQL query against an
    //! in-memory v=CURRENT SQLite store. That's deliberate — the
    //! original bug (da-luc8) was a column-rename that mocks would have
    //! masked. Hitting the migrated schema is the only way the
    //! `start_time → at` class of breakage surfaces.
    use super::*;
    use crate::test_util::{entry_builder, fresh_db};
    use crate::time::now_timestamp;
    use jiff::{SignedDuration, Timestamp};

    fn at(year: i32, month: u32, day: u32, hour: u32, min: u32) -> Timestamp {
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:00Z")
            .parse()
            .unwrap()
    }

    /// Seed `n` entries on `field` at strictly-increasing `at`s
    /// (one per minute starting 12:00). Returns them oldest-first, so
    /// `out.last()` is the newest.
    fn seed(db: &Db, field: &str, n: u32) -> Vec<Entry> {
        (0..n)
            .map(|i| {
                entry_builder(field)
                    .time_start_utc(at(2026, 5, 1, 12, i))
                    .insert(db)
            })
            .collect()
    }

    #[test]
    fn state_scoped_parse() {
        assert_eq!(
            parse_state_scoped("body:run:_"),
            Some(("body", "run", false, 1, 1))
        );
        assert_eq!(
            parse_state_scoped("body:run:_2-_3"),
            Some(("body", "run", false, 2, 3))
        );
        assert_eq!(
            parse_state_scoped("media:book:gatsby:__"),
            Some(("media", "book:gatsby", false, 2, 2))
        );
        for no in [
            "body:_",
            "body::_",
            ":run:_",
            "body:run:x",
            "mood:2024-03-16T09:15Z",
        ] {
            assert_eq!(parse_state_scoped(no), None, "{no}");
        }
    }

    // ─── parse_underscore_ordinal: pure unit coverage ────────────────────

    #[test]
    fn ordinal_pure_underscores() {
        assert_eq!(parse_underscore_ordinal("_"), Some(1));
        assert_eq!(parse_underscore_ordinal("__"), Some(2));
        assert_eq!(parse_underscore_ordinal("___"), Some(3));
        assert_eq!(parse_underscore_ordinal("____"), Some(4));
        assert_eq!(parse_underscore_ordinal("__________"), Some(10));
    }

    #[test]
    fn ordinal_numeric_form() {
        assert_eq!(parse_underscore_ordinal("_1"), Some(1));
        assert_eq!(parse_underscore_ordinal("_2"), Some(2));
        assert_eq!(parse_underscore_ordinal("_4"), Some(4));
        assert_eq!(parse_underscore_ordinal("_10"), Some(10));
        assert_eq!(parse_underscore_ordinal("_25"), Some(25));
    }

    #[test]
    fn ordinal_rejects_non_underscore_patterns() {
        assert_eq!(parse_underscore_ordinal(""), None);
        assert_eq!(parse_underscore_ordinal("foo"), None);
        assert_eq!(parse_underscore_ordinal("4"), None);
        assert_eq!(parse_underscore_ordinal("a_"), None);
    }

    #[test]
    fn ordinal_rejects_last_tokens() {
        // _LAST and friends are reserved — they must NOT match the
        // generic shorthand parser, otherwise the resolver's earlier
        // _LAST branch would never see them.
        assert_eq!(parse_underscore_ordinal("_LAST"), None);
        assert_eq!(parse_underscore_ordinal("_LAST_WITH_PROTECTION"), None);
    }

    #[test]
    fn ordinal_rejects_zero_and_mixed_forms() {
        // Ordinals are 1-indexed; "0th most-recent" is meaningless.
        assert_eq!(parse_underscore_ordinal("_0"), None);
        // The numeric form is single-underscore + digits. Multi-underscore
        // mixed with digits is undefined and falls through to the prefix
        // matcher rather than guessing an ordinal.
        assert_eq!(parse_underscore_ordinal("__1"), None);
        assert_eq!(parse_underscore_ordinal("___2"), None);
        // Trailing non-digits aren't accepted either.
        assert_eq!(parse_underscore_ordinal("_1a"), None);
        assert_eq!(parse_underscore_ordinal("_4 "), None);
    }

    // ─── Bare `_` and `_LAST` regression: the column-rename bug ──────────

    #[test]
    fn bare_underscore_returns_most_recent_against_v3_schema() {
        // The original da-luc8 reproducer: `_` SELECT'd
        // `COALESCE(start_time, end_time, create_time)`, which blew up
        // with "no such column: start_time" once the v3 pivot landed.
        // This test must exercise the real SQL — that's the only way
        // a future column rename surfaces here instead of in production.
        let db = fresh_db();
        let entries = seed(&db, "mood", 5);
        let got = resolve_quickid_single(&db, "_").expect("_ must resolve");
        assert_eq!(got.slug, entries[4].slug);
    }

    #[test]
    fn field_scoped_underscore_returns_most_recent_in_field() {
        // The mirror reproducer for `<field>:_` — same column-rename bug
        // lived in `last_live_entry_for_field`.
        let db = fresh_db();
        let _other = seed(&db, "sleep", 3);
        let mood = seed(&db, "mood", 4);
        let got = resolve_quickid_single(&db, "mood:_").expect("mood:_ must resolve");
        assert_eq!(got.slug, mood[3].slug);
        assert_eq!(got.field, "mood");
    }

    #[test]
    fn bare_underscore_empty_store_is_not_found() {
        let db = fresh_db();
        let err = resolve_quickid_single(&db, "_").unwrap_err();
        assert!(matches!(err, DatumError::NotFound(_)));
    }

    #[test]
    fn field_underscore_empty_store_is_not_found() {
        let db = fresh_db();
        let err = resolve_quickid_single(&db, "mood:_").unwrap_err();
        assert!(matches!(err, DatumError::NotFound(_)));
    }

    // ─── `_N` family: bare ───────────────────────────────────────────────

    #[test]
    fn bare_double_underscore_resolves_second_most_recent() {
        let db = fresh_db();
        let entries = seed(&db, "mood", 5);
        let got = resolve_quickid_single(&db, "__").unwrap();
        assert_eq!(got.slug, entries[3].slug);
    }

    #[test]
    fn bare_triple_underscore_resolves_third_most_recent() {
        let db = fresh_db();
        let entries = seed(&db, "mood", 5);
        let got = resolve_quickid_single(&db, "___").unwrap();
        assert_eq!(got.slug, entries[2].slug);
    }

    #[test]
    fn bare_underscore_chain_overflows_to_not_found() {
        let db = fresh_db();
        let _ = seed(&db, "mood", 3);
        // Four underscores, three entries — out of range.
        let err = resolve_quickid_single(&db, "____").unwrap_err();
        assert!(matches!(err, DatumError::NotFound(_)));
    }

    #[test]
    fn bare_numeric_form_resolves_nth() {
        let db = fresh_db();
        let entries = seed(&db, "mood", 5);
        let got4 = resolve_quickid_single(&db, "_4").unwrap();
        assert_eq!(got4.slug, entries[1].slug);
        let got5 = resolve_quickid_single(&db, "_5").unwrap();
        assert_eq!(got5.slug, entries[0].slug);
    }

    #[test]
    fn bare_numeric_form_overflows_to_not_found() {
        let db = fresh_db();
        let _ = seed(&db, "mood", 5);
        let err = resolve_quickid_single(&db, "_6").unwrap_err();
        assert!(matches!(err, DatumError::NotFound(_)));
        // Far-out-of-range still NotFound, not an unrelated SQL error.
        let err2 = resolve_quickid_single(&db, "_9999").unwrap_err();
        assert!(matches!(err2, DatumError::NotFound(_)));
    }

    #[test]
    fn numeric_and_count_forms_are_equivalent() {
        // Boundary case from the spec table: `_1` ≡ `_`, `_2` ≡ `__`.
        let db = fresh_db();
        let entries = seed(&db, "mood", 5);
        let bare = resolve_quickid_single(&db, "_").unwrap();
        let n1 = resolve_quickid_single(&db, "_1").unwrap();
        assert_eq!(bare.slug, n1.slug);

        let dbl = resolve_quickid_single(&db, "__").unwrap();
        let n2 = resolve_quickid_single(&db, "_2").unwrap();
        assert_eq!(dbl.slug, n2.slug);
        assert_eq!(n2.slug, entries[3].slug);
    }

    // ─── `_N` family: field-scoped ───────────────────────────────────────

    #[test]
    fn field_scoped_double_underscore_ignores_other_fields() {
        let db = fresh_db();
        let f_entries = seed(&db, "f", 3);
        let _g_entries = seed(&db, "g", 4);
        let got = resolve_quickid_single(&db, "f:__").unwrap();
        assert_eq!(got.field, "f");
        assert_eq!(got.slug, f_entries[1].slug);
    }

    #[test]
    fn field_scoped_top_resolves_only_that_field() {
        // Even though `g` has more (and newer) entries, `f:_` must
        // return the newest in `f`.
        let db = fresh_db();
        let f_entries = seed(&db, "f", 3);
        let _g_entries = seed(&db, "g", 4);
        let got = resolve_quickid_single(&db, "f:_").unwrap();
        assert_eq!(got.field, "f");
        assert_eq!(got.slug, f_entries[2].slug);
    }

    #[test]
    fn field_scoped_numeric_overflow_is_not_found() {
        let db = fresh_db();
        let _ = seed(&db, "f", 3);
        let err = resolve_quickid_single(&db, "f:_4").unwrap_err();
        assert!(matches!(err, DatumError::NotFound(_)));
    }

    #[test]
    fn field_scoped_with_no_entries_is_not_found() {
        // `f` has no entries; `g` has plenty. `f:___` must NOT spill
        // into `g`'s entries.
        let db = fresh_db();
        let _ = seed(&db, "g", 5);
        let err = resolve_quickid_single(&db, "f:___").unwrap_err();
        assert!(matches!(err, DatumError::NotFound(_)));
    }

    // ─── `_A-_B` range family (da-6n25) ──────────────────────────────────

    #[test]
    fn range_parse_accepts_both_endpoint_spellings() {
        // Either endpoint may be written in the count form or the
        // numeric form; both name the same span.
        assert_eq!(parse_underscore_range("_2-_10"), Some((false, 2, 10)));
        assert_eq!(
            parse_underscore_range("__-__________"),
            Some((false, 2, 10))
        );
        assert_eq!(
            parse_underscore_range("_2-__________"),
            Some((false, 2, 10))
        );
        assert_eq!(parse_underscore_range("_-_3"), Some((false, 1, 3)));
    }

    #[test]
    fn range_parse_normalizes_reversed_endpoints() {
        // "everything between these two rows" is the intent whichever
        // end the user types first.
        assert_eq!(parse_underscore_range("_10-_2"), Some((false, 2, 10)));
        assert_eq!(parse_underscore_range("_3-_3"), Some((false, 3, 3)));
    }

    #[test]
    fn range_parse_rejects_non_ranges() {
        // Half-written ranges, junk endpoints, and a three-part chain all
        // fall through to the matchers below rather than guessing.
        assert_eq!(parse_underscore_range("_2-"), None);
        assert_eq!(parse_underscore_range("-_2"), None);
        assert_eq!(parse_underscore_range("_2-_0"), None);
        assert_eq!(parse_underscore_range("_2-foo"), None);
        assert_eq!(parse_underscore_range("_1-_2-_3"), None);
        // The dashes in a date-shaped slug must not read as a range.
        assert_eq!(parse_underscore_range("2024-03-16T09:15Z"), None);
    }

    #[test]
    fn range_span_still_covers_the_lone_ordinal() {
        // A single ordinal is the degenerate span, so both spellings go
        // through the one query.
        assert_eq!(parse_underscore_span("_3"), Some((false, 3, 3)));
        assert_eq!(parse_underscore_span("___"), Some((false, 3, 3)));
        assert_eq!(parse_underscore_span("_2-_4"), Some((false, 2, 4)));
        assert_eq!(parse_underscore_span("nope"), None);
    }

    #[test]
    fn bare_range_resolves_the_run_newest_first() {
        let db = fresh_db();
        let entries = seed(&db, "mood", 6);
        // `_2-_4`: the 2nd, 3rd and 4th most recent, newest first.
        let got = resolve_quickid(&db, "_2-_4").unwrap();
        let slugs: Vec<_> = got.iter().map(|e| e.slug.clone()).collect();
        assert_eq!(
            slugs,
            vec![
                entries[4].slug.clone(),
                entries[3].slug.clone(),
                entries[2].slug.clone(),
            ],
        );
    }

    #[test]
    fn reversed_range_resolves_the_same_run() {
        let db = fresh_db();
        let _ = seed(&db, "mood", 6);
        let forward = resolve_quickid(&db, "_2-_4").unwrap();
        let reversed = resolve_quickid(&db, "_4-_2").unwrap();
        let fwd: Vec<_> = forward.iter().map(|e| e.slug.clone()).collect();
        let rev: Vec<_> = reversed.iter().map(|e| e.slug.clone()).collect();
        assert_eq!(fwd, rev);
    }

    #[test]
    fn range_spilling_past_the_end_yields_what_exists() {
        // `_4-_20` on a six-entry store is three rows, not an error —
        // the batch commands print every row they touch.
        let db = fresh_db();
        let entries = seed(&db, "mood", 6);
        let got = resolve_quickid(&db, "_4-_20").unwrap();
        let slugs: Vec<_> = got.iter().map(|e| e.slug.clone()).collect();
        assert_eq!(
            slugs,
            vec![
                entries[2].slug.clone(),
                entries[1].slug.clone(),
                entries[0].slug.clone(),
            ],
        );
    }

    #[test]
    fn range_entirely_past_the_end_is_empty() {
        let db = fresh_db();
        let _ = seed(&db, "mood", 3);
        assert!(resolve_quickid(&db, "_10-_20").unwrap().is_empty());
        // And the single-match resolver reports that as NotFound.
        let err = resolve_quickid_single(&db, "_10-_20").unwrap_err();
        assert!(matches!(err, DatumError::NotFound(_)));
    }

    #[test]
    fn field_scoped_range_stays_inside_its_field() {
        let db = fresh_db();
        let f_entries = seed(&db, "f", 5);
        let _g_entries = seed(&db, "g", 5);
        let got = resolve_quickid(&db, "f:_2-_3").unwrap();
        let slugs: Vec<_> = got.iter().map(|e| e.slug.clone()).collect();
        assert_eq!(
            slugs,
            vec![f_entries[3].slug.clone(), f_entries[2].slug.clone()],
        );
        assert!(got.iter().all(|e| e.field == "f"));
    }

    #[test]
    fn range_skips_tombstoned_rows() {
        // Ordinals count live entries only, so tombstoning a row inside
        // the run pulls the next live one in behind it.
        let db = fresh_db();
        let entries = seed(&db, "mood", 5);
        db.soft_delete_entry(&entries[3].slug)
            .expect("soft_delete the 2nd-most-recent");
        let got = resolve_quickid(&db, "_2-_3").unwrap();
        let slugs: Vec<_> = got.iter().map(|e| e.slug.clone()).collect();
        assert_eq!(
            slugs,
            vec![entries[2].slug.clone(), entries[1].slug.clone()],
        );
    }

    #[test]
    fn degenerate_range_matches_the_lone_ordinal() {
        let db = fresh_db();
        let _ = seed(&db, "mood", 5);
        let one = resolve_quickid_single(&db, "_3").unwrap();
        let span = resolve_quickid_single(&db, "_3-_3").unwrap();
        assert_eq!(one.slug, span.slug);
    }

    #[test]
    fn dashed_slug_is_not_stolen_by_the_range_parser() {
        // A real slug carries dashes. The range branch must not swallow
        // it before the exact-match branch gets a look.
        let db = fresh_db();
        let e = controlled(&db, "mood:2024-03-16T09:15Z", "abcdefghijkl", "mood");
        let got = resolve_quickid_single(&db, "mood:2024-03-16T09:15Z").unwrap();
        assert_eq!(got.hid, e.hid);
    }

    // ─── Tombstone fallthrough ───────────────────────────────────────────

    #[test]
    fn tombstoned_newest_is_skipped_for_bare_underscore() {
        // After the newest is tombstoned, `_` must return the next
        // live one — the resolver is live-only by contract.
        let db = fresh_db();
        let entries = seed(&db, "mood", 3);
        db.soft_delete_entry(&entries[2].slug)
            .expect("soft_delete newest");
        let got = resolve_quickid_single(&db, "_").unwrap();
        assert_eq!(got.slug, entries[1].slug);
    }

    #[test]
    fn tombstoned_newest_is_skipped_for_field_scoped() {
        let db = fresh_db();
        let f_entries = seed(&db, "f", 3);
        db.soft_delete_entry(&f_entries[2].slug)
            .expect("soft_delete newest in f");
        let got = resolve_quickid_single(&db, "f:_").unwrap();
        assert_eq!(got.slug, f_entries[1].slug);
    }

    // ─── _LAST / _LAST_WITH_PROTECTION still work ────────────────────────

    #[test]
    fn last_token_is_unchanged_by_n_family() {
        // Regression guard: introducing the `_+` parser must not
        // shadow `_LAST` (it has no last-docs ref so we expect that
        // specific error, not an underscore-shorthand miss).
        let db = fresh_db();
        let _ = seed(&db, "mood", 2);
        let err = resolve_quickid(&db, "_LAST").unwrap_err();
        assert!(
            matches!(err, DatumError::NoLastDocsRef),
            "_LAST should hit the no-last-docs-ref path, got: {err:?}"
        );
    }

    // ─── Cold ports from the pre-v3 #[cfg(any())] module (da-gkmc) ──────
    //
    // These tests exercise exact / prefix / wildcard precedence against a
    // real v3-schema SQLite store. They were gated off when the `entries`
    // table pivoted to (at, state, dur, following_state) and never
    // re-enabled — exactly the gap that let the da-luc8 column-rename bug
    // ship. Underscore-family ports (`_`, `<field>:_`, etc.) live above;
    // those four were dropped here because da-luc8 already covers them.
    //
    // Strategy: use entry_builder for time stamping + content_hash
    // distinctness, then mutate slug/hid to the controlled values the
    // assertions reference.

    /// Insert an entry with caller-controlled `slug` and `hid`. The
    /// builder picks unique default times so back-to-back fixtures land
    /// on distinct content_hashes and survive the live insert path.
    fn controlled(db: &Db, slug: &str, hid: &str, field: &str) -> Entry {
        use crate::entry::HID_LEN;
        use crate::ids::{Hid, Slug};
        assert_eq!(hid.len(), HID_LEN, "test hid must be {HID_LEN} chars");
        let mut e = entry_builder(field).build();
        e.slug = Slug::from(slug);
        e.hid = Hid::from(hid);
        db.insert_entry(&e)
            .expect("controlled fixture insert failed");
        e
    }

    // ── Exact id/slug ────────────────────────────────────────────────────

    #[test]
    fn exact_hid_resolves_to_its_entry() {
        let db = fresh_db();
        let e = controlled(&db, "coffee:0001", "abcdefghijkl", "coffee");
        controlled(&db, "tea:xxxx", "mnopqrstuvwx", "tea");

        let got = resolve_quickid_single(&db, e.hid.as_str()).unwrap();
        assert_eq!(got.slug, e.slug);
    }

    #[test]
    fn exact_slug_resolves_to_its_entry() {
        let db = fresh_db();
        let e = controlled(&db, "coffee:2024-06-01", "abcdefghijkl", "coffee");
        controlled(&db, "tea:xxxx", "mnopqrstuvwx", "tea");

        let got = resolve_quickid_single(&db, e.slug.as_str()).unwrap();
        assert_eq!(got.hid, e.hid);
    }

    // ── Prefix matching ─────────────────────────────────────────────────

    #[test]
    fn unique_hid_prefix_resolves() {
        let db = fresh_db();
        let e = controlled(&db, "mood:1", "ab3d0000zzzz", "mood");
        controlled(&db, "mood:2", "ffffffffffff", "mood");

        let got = resolve_quickid_single(&db, "ab3d").unwrap();
        assert_eq!(got.slug, e.slug);
    }

    #[test]
    fn ambiguous_prefix_errors_with_candidates() {
        let db = fresh_db();
        let e1 = controlled(&db, "mood:1", "abcdaaaaaaaa", "mood");
        let e2 = controlled(&db, "mood:2", "abceaaaaaaaa", "mood");

        let err = resolve_quickid_single(&db, "abc").unwrap_err();
        match err {
            DatumError::AmbiguousPrefix { prefix, candidates } => {
                assert_eq!(prefix, "abc");
                let hids: std::collections::HashSet<_> =
                    candidates.iter().map(|c| c.hid.clone()).collect();
                assert!(hids.contains(&e1.hid));
                assert!(hids.contains(&e2.hid));
            }
            other => panic!("expected AmbiguousPrefix, got {other:?}"),
        }
    }

    #[test]
    fn no_match_reports_not_found() {
        let db = fresh_db();
        controlled(&db, "coffee:1", "abcdefghijkl", "coffee");

        let err = resolve_quickid_single(&db, "does-not-exist").unwrap_err();
        assert!(matches!(err, DatumError::NotFound(ref s) if s == "does-not-exist"));
    }

    // ── Exact-match precedence ───────────────────────────────────────────

    #[test]
    fn exact_match_wins_over_longer_prefixes() {
        // A slug that is itself a prefix of another slug — plain
        // resolve_prefix would flag this as ambiguous, but exact has to
        // win.
        let db = fresh_db();
        let e = controlled(&db, "coffee:ab", "aaaabbbbcccc", "coffee");
        controlled(&db, "coffee:abc", "ddddeeeeffff", "coffee");
        controlled(&db, "coffee:abcd", "gggghhhhiiii", "coffee");

        let got = resolve_quickid_single(&db, "coffee:ab").unwrap();
        assert_eq!(got.slug, e.slug);
    }

    #[test]
    fn exact_hid_beats_slug_prefix() {
        // A bare hid that also happens to prefix another row's slug:
        // exact-hid match must win over the slug prefix candidate.
        let db = fresh_db();
        let target = controlled(&db, "mood:alpha", "abcdefghijkl", "mood");
        controlled(&db, "abcdefghijklbeta", "mnopqrstuvwx", "mood");

        let got = resolve_quickid_single(&db, "abcdefghijkl").unwrap();
        assert_eq!(got.slug, target.slug);
    }

    // ── Wildcards ────────────────────────────────────────────────────────

    #[test]
    fn slug_wildcard_expands_for_batch_callers() {
        let db = fresh_db();
        controlled(&db, "book:golden", "aaaaaaaaaaaa", "book");
        controlled(&db, "book:goldfish", "bbbbbbbbbbbb", "book");
        controlled(&db, "book:silver", "cccccccccccc", "book");

        let matches = resolve_quickid(&db, "book:gol*").unwrap();
        let slugs: std::collections::HashSet<_> = matches.iter().map(|e| e.slug.clone()).collect();
        assert_eq!(
            slugs,
            std::collections::HashSet::from([
                crate::ids::Slug::from("book:golden"),
                crate::ids::Slug::from("book:goldfish"),
            ]),
        );
    }

    #[test]
    fn slug_wildcard_on_single_target_errors_when_ambiguous() {
        let db = fresh_db();
        controlled(&db, "book:golden", "aaaaaaaaaaaa", "book");
        controlled(&db, "book:goldfish", "bbbbbbbbbbbb", "book");

        let err = resolve_quickid_single(&db, "book:gol*").unwrap_err();
        assert!(matches!(err, DatumError::AmbiguousPrefix { .. }));
    }

    #[test]
    fn single_char_wildcard_question_mark() {
        let db = fresh_db();
        let e = controlled(&db, "mood:a1", "aaaaaaaaaaaa", "mood");
        controlled(&db, "mood:ab", "bbbbbbbbbbbb", "mood");

        // `?` matches exactly one char, so `mood:a?` matches both
        // 7-char tails. Just assert expansion happened across both.
        let matches = resolve_quickid(&db, "mood:a?").unwrap();
        let slugs: std::collections::HashSet<_> = matches.iter().map(|e| e.slug.clone()).collect();
        assert_eq!(
            slugs,
            std::collections::HashSet::from([e.slug.clone(), crate::ids::Slug::from("mood:ab"),]),
        );
    }

    #[test]
    fn wildcard_does_not_match_tombstones() {
        let db = fresh_db();
        controlled(&db, "book:golden", "aaaaaaaaaaaa", "book");
        let ghost = controlled(&db, "book:goldfish", "bbbbbbbbbbbb", "book");
        db.soft_delete_entry(ghost.slug.as_str())
            .expect("soft_delete_entry");

        let matches = resolve_quickid(&db, "book:gol*").unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].slug, "book:golden");
    }

    // ─── quick_ordinals: what the listing prints must be what `_N`
    //     resolves to (da-8sx8) ─────────────────────────────────────────

    #[test]
    fn quick_ordinals_agree_with_the_resolver() {
        // The whole point of the map: a row labelled `_3` in `tail` must
        // be the row `_3` resolves to. Walk every ordinal and check both
        // directions against the live resolver.
        let db = fresh_db();
        seed(&db, "mood", 5);
        seed(&db, "coffee", 4);

        let map = quick_ordinals(&db).unwrap();
        assert_eq!(map.len(), 9);
        for (hid, ordinal) in &map {
            let resolved = resolve_quickid_single(&db, &ordinal.to_string()).unwrap();
            assert_eq!(&resolved.hid, hid, "{ordinal} should name {hid:?}");
        }
    }

    #[test]
    fn quick_ordinals_skip_tombstones_and_renumber() {
        // A deleted row leaves the ordering entirely — the rows below it
        // shift up, exactly as the resolver's `LIMIT 1 OFFSET` does.
        let db = fresh_db();
        let entries = seed(&db, "mood", 3);
        let newest = entries.last().unwrap();
        db.soft_delete_entry(newest.slug.as_str())
            .expect("soft_delete_entry");

        let map = quick_ordinals(&db).unwrap();
        assert!(!map.contains_key(&newest.hid));
        assert_eq!(map.get(&entries[1].hid), Some(&past(1)));
        assert_eq!(map.get(&entries[0].hid), Some(&past(2)));
    }

    #[test]
    fn quick_ordinals_stop_at_the_cap() {
        // Rows past the cap get no short form; the display falls back to
        // the hid for them.
        let db = fresh_db();
        // `seed`'s minute-per-row clock can't reach past 59; step by a
        // `Duration` instead so the run stays strictly increasing.
        let base = at(2026, 5, 1, 12, 0);
        let entries: Vec<Entry> = (0..QUICK_ORDINAL_CAP as i64 + 2)
            .map(|i| {
                entry_builder("tick")
                    .time_start_utc(base + SignedDuration::from_mins(i))
                    .insert(&db)
            })
            .collect();

        let map = quick_ordinals(&db).unwrap();
        assert_eq!(map.len(), QUICK_ORDINAL_CAP);
        assert_eq!(map.get(&entries.last().unwrap().hid), Some(&past(1)));
        // Oldest two rows fall off the end.
        assert_eq!(map.get(&entries[0].hid), None);
        assert_eq!(map.get(&entries[1].hid), None);
        assert_eq!(map.get(&entries[2].hid), Some(&past(QUICK_ORDINAL_CAP)));
    }

    // ─── past and future (da-xxmhn): `_N` counts back from now, `_+N`
    //     forward from it ──────────────────────────────────────────────

    fn past(n: usize) -> QuickRef {
        QuickRef { future: false, n }
    }

    fn future(n: usize) -> QuickRef {
        QuickRef { future: true, n }
    }

    /// Entries at −2 h, −1 h, +1 h and +2 h from now, in that order.
    fn around_now(db: &Db, field: &str) -> Vec<Entry> {
        [-2, -1, 1, 2]
            .into_iter()
            .map(|h| {
                entry_builder(field)
                    .time_start_utc(now_timestamp() + SignedDuration::from_hours(h))
                    .insert(db)
            })
            .collect()
    }

    #[test]
    fn future_ordinal_parse() {
        assert_eq!(parse_quick_ref("_+1"), Some(future(1)));
        assert_eq!(parse_quick_ref("_+12"), Some(future(12)));
        assert_eq!(parse_quick_ref("_1"), Some(past(1)));
        for no in ["_+", "_+0", "_++1", "_+-1", "_+1a", "+1", "_+ 1"] {
            assert_eq!(parse_quick_ref(no), None, "{no}");
        }
        assert_eq!(parse_underscore_range("_+3-_+1"), Some((true, 1, 3)));
        // A range does not cross now.
        assert_eq!(parse_underscore_range("_2-_+1"), None);
        assert_eq!(
            parse_state_scoped("body:run:_+2"),
            Some(("body", "run", true, 2, 2))
        );
    }

    #[test]
    fn past_ordinals_skip_the_future_and_future_ones_count_forward() {
        let db = fresh_db();
        let [m2, m1, p1, p2] = <[Entry; 4]>::try_from(around_now(&db, "mood")).unwrap();
        let hid = |p: &str| resolve_quickid_single(&db, p).unwrap().hid;
        assert_eq!(hid("_"), m1.hid);
        assert_eq!(hid("_1"), m1.hid);
        assert_eq!(hid("__"), m2.hid);
        assert_eq!(hid("_2"), m2.hid);
        assert_eq!(hid("_+1"), p1.hid);
        assert_eq!(hid("_+2"), p2.hid);
        assert!(resolve_quickid(&db, "_3").unwrap().is_empty());
        assert!(resolve_quickid(&db, "_+3").unwrap().is_empty());
        let run: Vec<Hid> = resolve_quickid(&db, "_+2-_+1")
            .unwrap()
            .into_iter()
            .map(|e| e.hid)
            .collect();
        assert_eq!(run, vec![p1.hid.clone(), p2.hid.clone()]);
        assert_eq!(hid("mood:_+1"), p1.hid);
        assert_eq!(hid("mood:_"), m1.hid);

        let map = quick_ordinals(&db).unwrap();
        assert_eq!(map.get(&m1.hid), Some(&past(1)));
        assert_eq!(map.get(&m2.hid), Some(&past(2)));
        assert_eq!(map.get(&p1.hid), Some(&future(1)));
        assert_eq!(map.get(&p2.hid), Some(&future(2)));
        for (hid, r) in &map {
            assert_eq!(
                &resolve_quickid_single(&db, &r.to_string()).unwrap().hid,
                hid
            );
        }
    }

    #[test]
    fn field_scoped_future_picks_that_fields_nearest() {
        let db = fresh_db();
        let coffee = around_now(&db, "coffee");
        // Another field's future entry, nearer now than coffee's.
        entry_builder("mood")
            .time_start_utc(now_timestamp() + SignedDuration::from_mins(5))
            .insert(&db);
        let one = resolve_quickid_single(&db, "coffee:_+1").unwrap();
        assert_eq!(one.hid, coffee[2].hid);
    }

    #[test]
    fn state_scoped_future_counts_its_states_forward() {
        let db = fresh_db();
        let at = |h: i64, state: &str| {
            entry_builder("body")
                .state(serde_json::json!(state))
                .time_start_utc(now_timestamp() + SignedDuration::from_hours(h))
                .insert(&db)
        };
        at(-1, "run");
        at(1, "walk");
        let run = at(2, "run");
        let got = resolve_quickid_single(&db, "body:run:_+1").unwrap();
        assert_eq!(got.hid, run.hid);
    }

    #[test]
    fn exact_slug_wins_over_wildcard() {
        // A literal slug with no wildcard chars must short-circuit
        // straight to exact_live_match — even when sibling rows would
        // have been wildcard-eligible. Smoke test for the precedence
        // rule in resolve_quickid.
        let db = fresh_db();
        let e = controlled(&db, "book:goldfish", "aaaaaaaaaaaa", "book");
        controlled(&db, "book:goldfinger", "bbbbbbbbbbbb", "book");

        let got = resolve_quickid_single(&db, "book:goldfish").unwrap();
        assert_eq!(got.slug, e.slug);
    }
}
