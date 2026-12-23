//! `entries`-row → [`Entry`] adapters.
//!
//! [`row_to_entry_public`] is the only `pub` surface here: external crates
//! (`views/state_change`, `ids/resolve`, `conflicts`)
//! all build their own `SELECT * FROM entries` queries and need a way to
//! materialize a row without going through the typed `Db` API.
//!
//! da-5ns: rebuilt to read the new (at, state, dur,
//! following_state, verb) shape. Sub-bead 1 stub — sub-bead 3 wires
//! verb-derivation into the insert side.

use chrono::{DateTime, Utc};
use serde_json::Value as JsonValue;

use crate::dur::Dur;
use crate::entry::{Entry, Verb};
use crate::time::DatumTime;

/// Row → `Entry` adapter for callers that build their own queries over the
/// `entries` table, outside the normal `Db` API surface.
pub fn row_to_entry_public(row: &rusqlite::Row<'_>) -> rusqlite::Result<Entry> {
    row_to_entry(row)
}

/// Where each column `row_to_entry` reads sits in a statement's result,
/// resolved once per column list rather than by name on every row (da-34bvt):
/// rusqlite's `row.get("name")` scans the columns case-insensitively, and the
/// 38 of those a row were half the time `SELECT * FROM entries` took to decode
/// 90k rows (1.0 s, now 0.5 s; stepping SQLite is 0.09 s of it).
macro_rules! columns {
    ($($c:ident),* $(,)?) => {
        #[derive(Clone, Copy, Default)]
        struct Ix { $($c: Option<usize>,)* }

        impl Ix {
            /// Each column's first index by name, case-insensitively, as
            /// `Statement::column_index` finds it.
            fn of(stmt: &rusqlite::Statement<'_>) -> Ix {
                let mut ix = Ix::default();
                for i in (0..stmt.column_count()).rev() {
                    let Ok(name) = stmt.column_name(i) else { continue };
                    $(if name.eq_ignore_ascii_case(stringify!($c)) { ix.$c = Some(i); })*
                }
                ix
            }
        }
    };
}

#[rustfmt::skip]
columns!(
    hid, slug, content_hash, field, verb, state, dur, dur_uncertainty, following_state, data, at,
    at_offset, at_tz, at_uncertainty, create_time, modify_time, deleted_at, alias_chain,
    parser_version, user_asserted_last_state, extra_metadata, lat, lon, location, client_id,
    superseded_by, conflicts, id_structure, field_structure, raw_input,
);

thread_local! {
    /// The last column list decoded on this thread and its [`Ix`]. A
    /// statement's names are compared with it on every row, which costs one
    /// pass over the columns, too little to measure; a different list
    /// (another statement, or the same columns in another order) resolves
    /// again.
    static LAST: std::cell::RefCell<(Vec<String>, Ix)> = Default::default();
}

fn ix_for(stmt: &rusqlite::Statement<'_>) -> Ix {
    LAST.with_borrow_mut(|(names, ix)| {
        let n = stmt.column_count();
        let same = names.len() == n
            && names
                .iter()
                .enumerate()
                .all(|(i, name)| stmt.column_name(i).is_ok_and(|c| c == name));
        if !same {
            *names = (0..n)
                .map(|i| stmt.column_name(i).unwrap_or_default().to_owned())
                .collect();
            *ix = Ix::of(stmt);
        }
        *ix
    })
}

pub(super) fn row_to_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<Entry> {
    let ix = ix_for(row.as_ref());
    // A column `row_to_entry` needs, missing, fails as `row.get(name)` did.
    macro_rules! get {
        ($c:ident) => {
            match ix.$c {
                Some(i) => row.get(i),
                None => Err(rusqlite::Error::InvalidColumnName(stringify!($c).into())),
            }
        };
        ($c:ident: $t:ty) => {{
            let v: $t = get!($c)?;
            v
        }};
    }
    // A column a schema may predate reads as `None` where it is missing.
    macro_rules! tolerant {
        ($c:ident) => {
            ix.$c.and_then(|i| row.get(i).ok().flatten())
        };
    }
    let json = |s: Option<String>| -> Option<JsonValue> { serde_json::from_str(&s?).ok() };
    let utc = |s: String| -> rusqlite::Result<DateTime<Utc>> {
        s.parse().map_err(|e: chrono::ParseError| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.into())
        })
    };

    let verb: Verb = get!(verb: String).parse().map_err(|e: String| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.into())
    })?;

    // The two uncertainties are stored beside their subject, not inside
    // it, so they are read here and folded onto `Dur` / `DatumTime` — the
    // types that own them (da-b8rs).
    let dur: Option<Dur> = get!(dur: Option<String>)
        .and_then(|s| Dur::parse(&s))
        .map(|d| d.with_uncertainty(tolerant!(dur_uncertainty)));

    let at = build_datum_time(
        get!(at)?,
        get!(at_offset)?,
        get!(at_tz)?,
        get!(at_uncertainty)?,
    );

    Ok(Entry {
        hid: get!(hid)?,
        slug: get!(slug)?,
        content_hash: get!(content_hash)?,
        field: get!(field)?,
        verb,
        state: json(get!(state)?),
        dur,
        following_state: json(get!(following_state)?),
        data: json(get!(data)?),
        at,
        lat: get!(lat)?,
        lon: get!(lon)?,
        location: get!(location)?,
        create_time: utc(get!(create_time)?)?,
        modify_time: utc(get!(modify_time)?)?,
        client_id: get!(client_id)?,
        deleted_at: get!(deleted_at: Option<String>).and_then(|s| s.parse().ok()),
        // Tolerant `get` for the same reason `dur_uncertainty` above is:
        // the migration runner materializes rows through this mapper
        // mid-walk, against a schema that predates the column (da-uxgv
        // adds it at v35). A missing column reads as `None`, which is the
        // right answer for every DB that has not reached v35 yet.
        superseded_by: tolerant!(superseded_by),
        conflicts: json(tolerant!(conflicts)),
        id_structure: get!(id_structure)?,
        field_structure: get!(field_structure)?,
        // §5 #11: raw_input went from `String` with empty-string sentinel
        // to `Option<String>`. Existing rows have empty strings; map them
        // to `None` at the boundary so readers don't have to special-case
        // (`is_empty()` ≡ `is_none()`).
        raw_input: get!(raw_input: Option<String>).filter(|s| !s.is_empty()),
        alias_chain: json(get!(alias_chain)?),
        parser_version: get!(parser_version: i64) as u32,
        user_asserted_last_state: json(get!(user_asserted_last_state)?),
        extra_metadata: json(get!(extra_metadata)?),
    })
}

pub(super) fn build_datum_time(
    utc_str: Option<String>,
    offset: Option<i32>,
    tz: Option<String>,
    uncertainty: Option<String>,
) -> Option<DatumTime> {
    let utc_str = utc_str?;
    let utc: DateTime<Utc> = utc_str.parse().ok()?;
    // A NULL `at_tz` means the zone is unknown — never "UTC" (da-vfbq) — and a
    // NULL `at_uncertainty` that we were not told how precisely the time is
    // known, which is not a claim that it is exact (da-b8rs).
    Some(
        DatumTime::from_stored(utc, offset.unwrap_or(0), tz.as_deref())
            .with_uncertainty(uncertainty),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::{entry_builder, fresh_db};

    fn decoded(rows: &mut rusqlite::Rows<'_>) -> Entry {
        row_to_entry(rows.next().unwrap().unwrap()).unwrap()
    }

    /// da-34bvt: the indices are resolved once per column list, so a row
    /// decodes the same from statements whose columns stand in other orders,
    /// their rows interleaved on one thread, and a column a schema may
    /// predate reads as `None` where a statement lacks it.
    #[test]
    fn a_row_decodes_the_same_whatever_the_column_order() {
        let db = fresh_db();
        entry_builder("mood")
            .verb(Verb::Switch)
            .state(serde_json::json!("happy"))
            .extra_data(serde_json::json!({"note": "x", "n": [1, 2]}))
            .insert(&db);
        entry_builder("coffee")
            .state(serde_json::json!(2))
            .insert(&db);
        db.conn()
            .execute(
                "UPDATE entries SET conflicts = '[\"state\"]', dur = 'PT30M', \
                 dur_uncertainty = 'PT5M', at_uncertainty = 'PT1M', \
                 superseded_by = 'zzz' WHERE field = 'coffee'",
                [],
            )
            .unwrap();
        let names: Vec<String> = {
            let stmt = db.conn().prepare("SELECT * FROM entries").unwrap();
            stmt.column_names().map(String::from).collect()
        };
        let select =
            |names: Vec<&str>| format!("SELECT {} FROM entries ORDER BY field", names.join(", "));
        let reversed = select(names.iter().rev().map(String::as_str).collect());
        let older = select(
            names
                .iter()
                .map(String::as_str)
                .filter(|n| !["dur_uncertainty", "superseded_by", "conflicts"].contains(n))
                .collect(),
        );

        let mut all = db
            .conn()
            .prepare("SELECT * FROM entries ORDER BY field")
            .unwrap();
        let mut rev = db.conn().prepare(&reversed).unwrap();
        let mut old = db.conn().prepare(&older).unwrap();
        let (mut all, mut rev, mut old) = (
            all.query([]).unwrap(),
            rev.query([]).unwrap(),
            old.query([]).unwrap(),
        );
        for field in ["coffee", "mood"] {
            let e = decoded(&mut all);
            assert_eq!(e.field, field);
            assert_eq!(format!("{:?}", decoded(&mut rev)), format!("{e:?}"));
            let mut lacking = e.clone();
            lacking.superseded_by = None;
            lacking.conflicts = None;
            lacking.dur = lacking.dur.map(|d| d.with_uncertainty(None));
            assert_eq!(format!("{:?}", decoded(&mut old)), format!("{lacking:?}"));
            if field == "coffee" {
                assert_eq!(e.conflicts, Some(serde_json::json!(["state"])));
                assert_eq!(e.superseded_by.as_deref(), Some("zzz"));
                assert_ne!(format!("{lacking:?}"), format!("{e:?}"));
            }
        }
    }

    /// A row's time is written back as it was read: an unknown zone at +00:00
    /// is not `UTC`, an old import's offset stays without a name, and what no
    /// jiff `ZonedDateTime` says stands, for `check tz` to name.
    #[test]
    fn a_stored_time_is_unchanged_by_a_read_and_a_write() {
        let db = fresh_db();
        let hid = entry_builder("coffee").insert(&db).hid;
        for (at, offset, tz) in [
            ("2026-01-02T03:04:05.678+00:00", 0, None),
            ("2026-01-02T03:04:05.678+00:00", 0, Some("UTC")),
            ("2026-01-02T03:04:05.678+00:00", 330, None),
            ("2026-01-02T03:04:05.678+00:00", 60, Some("Europe/Berlin")),
            ("2026-01-02T03:04:05.678+00:00", 120, Some("UTC+2")),
            ("2026-01-02T03:04:05.678+00:00", 2000, Some("Mars/Base")),
            ("2026-12-22T18:00:00+00:00", -480, Some("America/Vancouver")),
            ("9999-12-31T22:00:00+00:00", 60, Some("Europe/Berlin")),
            ("2016-12-31T23:59:60+00:00", 0, Some("UTC")),
        ] {
            (db.conn())
                .execute(
                    "UPDATE entries SET at = ?1, at_offset = ?2, at_tz = ?3",
                    (at, offset, tz),
                )
                .unwrap();
            let mut entry = db.get_entry(hid.as_str()).unwrap();
            entry.state = Some(serde_json::json!([at, offset, tz]));
            db.save_existing_entry(&entry).unwrap();
            let stored: (String, i32, Option<String>, String) = (db.conn())
                .query_row("SELECT at, at_offset, at_tz, state FROM entries", [], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                })
                .unwrap();
            let state = entry.state.unwrap().to_string();
            assert_eq!(stored, (at.into(), offset, tz.map(String::from), state));
        }
    }
}
