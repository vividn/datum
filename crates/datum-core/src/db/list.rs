//! Multi-row read paths: per-field lists, time-window lists, and the unified
//! `list_entries` query that backs `tail`/`head`.

use jiff::Timestamp;
use rusqlite::params;
use serde_json::Value as JsonValue;

use crate::entry::Entry;
use crate::error::{DatumError, Result};
use crate::time::TimestampExt;

use super::row_mapper::{build_datum_time, row_to_entry};
use super::spec::NOT_META_FIELD_SQL;
use super::types::{
    time_expr, ListParams, TimeMetric, TimelineEntry, LIVE_SQL, NOT_FLAG_OR_META_SQL,
};
use super::Db;

impl Db {
    /// Query live entries for a field, newest `at` first. A timeless
    /// row (`at IS NULL`) sorts last, as older than every timed row
    /// (SQLite puts NULL last descending).
    pub fn entries_for_field(&self, field: &str, limit: Option<usize>) -> Result<Vec<Entry>> {
        let sql = format!(
            "SELECT * FROM entries
             WHERE field = ?1 AND {LIVE_SQL}
             ORDER BY {} DESC{}",
            time_expr(TimeMetric::At),
            limit.map(|l| format!(" LIMIT {l}")).unwrap_or_default()
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![field], row_to_entry)?;
        rows.map(|r| r.map_err(DatumError::Db)).collect()
    }

    /// Query live entries for a field, oldest `at` first. A timeless
    /// row sorts first, the mirror of [`Self::entries_for_field`].
    pub fn entries_for_field_asc(&self, field: &str, limit: Option<usize>) -> Result<Vec<Entry>> {
        let sql = format!(
            "SELECT * FROM entries
             WHERE field = ?1 AND {LIVE_SQL}
             ORDER BY {} ASC{}",
            time_expr(TimeMetric::At),
            limit.map(|l| format!(" LIMIT {l}")).unwrap_or_default()
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![field], row_to_entry)?;
        rows.map(|r| r.map_err(DatumError::Db)).collect()
    }

    /// Unified entry query for `tail` / `head`.
    ///
    /// Applies optional field filter, a time window bounded by the selected
    /// [`TimeMetric`], a limit (last-N for tail, first-N for head), and an
    /// optional final reverse. The returned vec is oldest-first by default
    /// (so tail's output reads top-to-bottom in chronological order).
    pub fn list_entries(&self, params: &ListParams) -> Result<Vec<Entry>> {
        self.list_rows("*", params, row_to_entry)
    }

    /// [`Self::list_entries`]' rows, in its order, as the columns `stats`
    /// reads of them: a row's `data` can be any size, and reading and
    /// decoding it was most of what a timeline cost (da-ypz6c).
    pub fn list_timeline(&self, params: &ListParams) -> Result<Vec<TimelineEntry>> {
        const COLUMNS: &str = "hid, state, at, at_offset, at_tz, \
             at_uncertainty, client_id, json_extract(extra_metadata, '$.track')";
        self.list_rows(COLUMNS, params, |row| {
            Ok(TimelineEntry {
                hid: row.get(0)?,
                state: (row.get::<_, Option<String>>(1)?)
                    .and_then(|s| serde_json::from_str(&s).ok()),
                at: build_datum_time(row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?),
                client_id: row.get(6)?,
                declaration: (row.get_ref(7)?.as_str())
                    .is_ok_and(|verb| verb.parse::<crate::action::Action>().is_ok()),
            })
        })
    }

    fn list_rows<T>(
        &self,
        columns: &str,
        params: &ListParams,
        read: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>> {
        let (sql, bindings) = list_entries_sql(columns, params);
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bindings.iter()), read)?;
        let mut results: Vec<T> = rows
            .map(|r| r.map_err(DatumError::Db))
            .collect::<Result<_>>()?;

        // Normalize to oldest-first; then honour the caller's reverse.
        if !params.head {
            results.reverse();
        }
        if params.reverse {
            results.reverse();
        }
        Ok(results)
    }

    /// The distinct `(state, client_id)`, among `states`, of the rows
    /// [`Self::list_entries`] filters in but its time bounds leave out,
    /// declarations aside ([`crate::track::NOT_A_DECLARATION_SQL`]): what a
    /// reader of the window needs of the rest of the history without
    /// reading its rows (da-vq29c). A seek per state on
    /// `entries_field_states`, so it costs those states' rows and not the
    /// field's history (da-cwpr1). Empty when `params` is unbounded.
    pub fn distinct_states_outside(
        &self,
        params: &ListParams,
        states: &[JsonValue],
    ) -> Result<Vec<(Option<JsonValue>, String)>> {
        let Some((window, window_bindings)) = list_window_sql(params) else {
            return Ok(Vec::new());
        };
        let (filter, mut bindings) = list_filter_sql(params);
        let among = vec!["?"; states.len()].join(", ");
        bindings.extend(states.iter().map(JsonValue::to_string));
        bindings.extend(window_bindings);
        let sql = format!(
            "SELECT DISTINCT state, client_id FROM entries
             WHERE {filter} AND state IN ({among}) AND {} AND NOT ({window})",
            crate::track::NOT_A_DECLARATION_SQL
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bindings.iter()), |row| {
            let state =
                (row.get::<_, Option<String>>(0)?).and_then(|s| serde_json::from_str(&s).ok());
            Ok((state, row.get(1)?))
        })?;
        rows.map(|r| r.map_err(DatumError::Db)).collect()
    }

    /// Live entries whose `create_time` is strictly greater than `since`,
    /// optionally filtered by `field`. Ordered oldest-first so `tail --watch`
    /// can append rows as they arrive.
    pub fn list_entries_created_after(
        &self,
        fields: &[&str],
        since: Timestamp,
    ) -> Result<Vec<Entry>> {
        let mut sql = format!("SELECT * FROM entries WHERE {LIVE_SQL} AND create_time > ?");
        let mut bindings: Vec<String> = vec![since.to_rfc3339()];
        if !fields.is_empty() {
            if fields.len() == 1 {
                sql.push_str(" AND field = ?");
            } else {
                let qs = vec!["?"; fields.len()].join(", ");
                sql.push_str(&format!(" AND field IN ({qs})"));
            }
            bindings.extend(fields.iter().map(|f| f.to_string()));
        }
        sql.push_str(" ORDER BY create_time ASC, slug ASC");

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bindings.iter()), row_to_entry)?;
        rows.map(|r| r.map_err(DatumError::Db)).collect()
    }

    /// Stream every live entry through `f`, without buffering the whole set
    /// in memory. Rows are yielded in slug order (stable across backups).
    ///
    /// The callback's error type is generic so callers can propagate I/O and
    /// serialization failures alongside database errors without wrapping.
    pub fn visit_all_entries<E, F>(&self, mut f: F) -> std::result::Result<(), E>
    where
        F: FnMut(Entry) -> std::result::Result<(), E>,
        E: From<DatumError>,
    {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT * FROM entries WHERE {LIVE_SQL} ORDER BY slug ASC"
            ))
            .map_err(|e| E::from(DatumError::Db(e)))?;
        let rows = stmt
            .query_map([], row_to_entry)
            .map_err(|e| E::from(DatumError::Db(e)))?;
        for row in rows {
            let entry = row.map_err(|e| E::from(DatumError::Db(e)))?;
            f(entry)?;
        }
        Ok(())
    }

    /// Every entry in the store, **including tombstoned and superseded
    /// rows**, in slug order.
    /// Undo uses this to locate deleted entries by slug/hid before restoring
    /// them; `dm check` uses it for bulk integrity scans.
    pub fn list_including_deleted(&self) -> Result<Vec<Entry>> {
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM entries ORDER BY slug ASC")?;
        let rows = stmt.query_map([], row_to_entry)?;
        rows.map(|r| r.map_err(DatumError::Db)).collect()
    }

    /// Slugs of rows with `deleted_at` set (tombstones).
    pub fn tombstone_ids(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT slug FROM entries WHERE deleted_at IS NOT NULL ORDER BY slug ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        rows.map(|r| r.map_err(DatumError::Db)).collect()
    }
}

/// The SQL + bindings for [`Db::list_entries`], split out so the plan can
/// be asserted (da-vmjh). The window read every render surface makes —
/// `TimeMetric::At`, bounded at both ends — must be served by
/// `entries_at`, the partial `(at, slug) WHERE deleted_at
/// IS NULL` index: it covers the range AND the whole ORDER BY, so the read
/// touches only the rows in the window and never sorts. The listing's,
/// `TimeMetric::Hybrid`, is served the same way by `entries_hybrid`.
pub(super) fn list_entries_sql(columns: &str, params: &ListParams) -> (String, Vec<String>) {
    let metric_expr: &str = time_expr(params.metric);
    let (filter, mut bindings) = list_filter_sql(params);
    let mut sql = format!("SELECT {columns} FROM entries WHERE {filter}");
    if let Some((window, b)) = list_window_sql(params) {
        sql.push_str(&format!(" AND {window}"));
        bindings.extend(b);
    }

    // For tail we want the LAST N by metric, so sort DESC + LIMIT then
    // reverse; for head we want FIRST N, so sort ASC + LIMIT. Secondary
    // sort by `slug` keeps tied metric timestamps in a deterministic
    // order — slugs embed the timestamp so same-metric rows sort stably.
    let order_dir = if params.head { "ASC" } else { "DESC" };
    let mut order = format!(" ORDER BY {metric_expr} {order_dir}, slug {order_dir}");
    if let Some(n) = params.limit {
        order.push_str(&format!(" LIMIT {n}"));
    }

    // da-mhcla: the rows before a cursor row in that order, spelled as a
    // range: SQLite seeks an expression index on `<=` and not on a row
    // value `(metric, slug) < (?, ?)`, which walked from the live end.
    // And the rows after one (da-lqz3j), the same range the other way.
    for (cursor, op) in [(&params.before, '<'), (&params.after, '>')] {
        if let Some((time, slug)) = cursor {
            let time = time.to_rfc3339();
            sql.push_str(&format!(
                " AND {metric_expr} {op}= ? AND ({metric_expr} {op} ? OR slug {op} ?)"
            ));
            bindings.extend([time.clone(), time, slug.clone()]);
        }
    }
    sql.push_str(&order);

    (sql, bindings)
}

/// [`list_entries_sql`]'s WHERE clause but for its time bounds.
fn list_filter_sql(params: &ListParams) -> (String, Vec<String>) {
    let mut sql = LIVE_SQL.to_string();
    let mut bindings: Vec<String> = Vec::new();

    // da-5ns / da-r17h: a timeless row (bare `add`/`note`, or any
    // `-T`/--no-timestamp insert) stores `at IS NULL` (its
    // slug is `field:<create_time>c`, not a stub timestamp). The Occur
    // metric (chronological "when did this happen") must skip those
    // rows; Modify / Hybrid still see them.
    if params.metric == TimeMetric::At {
        sql.push_str(" AND at IS NOT NULL");
    }
    // da-ghlx: default-filter review markers (`extra_metadata.flag =
    // true`, da-dnnn) and protocol notes (`extra_metadata.meta =
    // true`, da-xn8j).
    if !params.include_meta && !params.include_notes {
        sql.push_str(&format!(" AND {NOT_FLAG_OR_META_SQL}"));
    }
    // da-lc26c: entries that describe the database — specs, layouts —
    // are not life data either. Naming the field (`tail spec`) asks for it.
    if !params.include_meta && params.fields.is_empty() {
        sql.push_str(&format!(" AND {NOT_META_FIELD_SQL}"));
    }
    if !params.fields.is_empty() {
        // One name → `= ?` (equivalent, slightly tighter plan); two or
        // more → `IN (?, ?, …)` so a multi-field tail merges via the
        // `entries_field_at` index instead of scanning.
        if params.fields.len() == 1 {
            sql.push_str(" AND field = ?");
        } else {
            let qs = vec!["?"; params.fields.len()].join(", ");
            sql.push_str(&format!(" AND field IN ({qs})"));
        }
        bindings.extend(params.fields.iter().cloned());
    }
    if !params.states.is_empty() {
        // The state itself, or an element of an array state, each as its
        // JSON text: `json_each` gives a scalar as SQL, so it is quoted
        // back, and true/false come as 1/0 (da-w48r3).
        let qs = vec!["?"; params.states.len()].join(", ");
        sql.push_str(&format!(
            " AND (state IN ({qs}) OR EXISTS (\
             SELECT 1 FROM json_each(CASE WHEN NOT json_valid(state) THEN '[]' \
             WHEN json_type(state) = 'array' THEN state ELSE '[]' END) e \
             WHERE CASE e.type WHEN 'true' THEN 'true' WHEN 'false' THEN 'false' \
             WHEN 'object' THEN e.value WHEN 'array' THEN e.value \
             ELSE json_quote(e.value) END IN ({qs})))"
        ));
        bindings.extend(params.states.iter().cloned());
        bindings.extend(params.states.iter().cloned());
    }
    (sql, bindings)
}

/// [`list_entries_sql`]'s time bounds, `None` when it has none.
fn list_window_sql(params: &ListParams) -> Option<(String, Vec<String>)> {
    let metric_expr: &str = time_expr(params.metric);
    let bounds = [(">=", params.start_utc), ("<=", params.end_utc)];
    let (sql, bindings): (Vec<String>, Vec<String>) = (bounds.into_iter())
        .filter_map(|(op, t)| Some((format!("{metric_expr} {op} ?"), t?.to_rfc3339())))
        .unzip();
    (!sql.is_empty()).then(|| (sql.join(" AND "), bindings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::types::TimeMetric;

    fn plan(db: &Db, params: &ListParams) -> String {
        let (sql, bindings) = list_entries_sql("*", params);
        let mut stmt = db
            .conn
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap();
        stmt.query_map(rusqlite::params_from_iter(bindings.iter()), |r| {
            r.get::<_, String>(3)
        })
        .unwrap()
        .collect::<rusqlite::Result<Vec<String>>>()
        .unwrap()
        .join("\n")
    }

    /// da-vmjh item 4: the window read every render surface makes is
    /// index-bounded. `dayview` / `nowview` fetch `TimeMetric::At`
    /// between two instants with no field filter; `entries_at` —
    /// partial `(at, slug) WHERE deleted_at IS NULL` — covers the
    /// range and the whole ORDER BY, so the plan is one SEARCH with no sort
    /// and no scan. Recorded here so a later edit to the predicate (a
    /// metric change, a new default filter that is not sargable) cannot
    /// quietly turn the last-few-days read back into a whole-history one.
    #[test]
    fn the_render_window_read_is_index_bounded() {
        let db = Db::open_in_memory().unwrap();
        let plan = plan(
            &db,
            &ListParams {
                metric: TimeMetric::At,
                start_utc: Some("2026-09-12T00:00:00Z".parse().unwrap()),
                end_utc: Some("2026-09-14T12:00:00Z".parse().unwrap()),
                ..Default::default()
            },
        );
        assert!(
            plan.contains("SEARCH entries USING INDEX entries_at"),
            "expected the window to be walked on entries_at, got:\n{plan}"
        );
        assert!(
            !plan.contains("SCAN entries"),
            "a SCAN reads the whole history for a two-day window, got:\n{plan}"
        );
        assert!(
            !plan.contains("TEMP B-TREE"),
            "the index covers the ORDER BY; a sort means it stopped doing so, got:\n{plan}"
        );
    }

    /// da-2vgj1: the listing orders by `at ?? create_time`, and
    /// every read of it walks an index in that order: `tail`, `tail -t`, a
    /// page above a cursor row (da-mhcla: a pager deep in a long history
    /// must not read from the live end down to its place), and each with a
    /// field named.
    #[test]
    fn the_listing_reads_are_index_ordered() {
        let db = Db::open_in_memory().unwrap();
        let time: Timestamp = "2026-09-12T00:00:00Z".parse().unwrap();
        let before = Some((time, "walk:2026-09-12T00:00:00.000Z".to_string()));
        for fields in [vec![], vec!["walk".to_string()]] {
            let index = if fields.is_empty() {
                "entries_hybrid"
            } else {
                "entries_live_field_hybrid"
            };
            let listing = ListParams {
                fields,
                limit: Some(10),
                ..Default::default()
            };
            let reads = [
                listing.clone(),
                ListParams {
                    end_utc: Some(time),
                    ..listing.clone()
                },
                ListParams {
                    before: before.clone(),
                    ..listing.clone()
                },
                // da-lqz3j: and a page below one, toward the live end.
                ListParams {
                    after: before.clone(),
                    head: true,
                    ..listing
                },
            ];
            for (i, params) in reads.into_iter().enumerate() {
                let plan = plan(&db, &params);
                assert!(
                    plan.contains(&format!("USING INDEX {index}")),
                    "expected {index} for {params:?}, got:\n{plan}"
                );
                // A bound is a seek, not a walk from the live end down to it.
                assert!(
                    i == 0 || plan.contains("<expr><?)") || plan.contains("<expr>>?)"),
                    "expected a seek to the bound for {params:?}, got:\n{plan}"
                );
                assert!(
                    !plan.contains("TEMP B-TREE"),
                    "the index covers the ORDER BY for {params:?}, got:\n{plan}"
                );
            }
        }
    }

    /// da-ypz6c: a timeline is the listing's rows, one for one and in its
    /// order, under every filter: a declaration, a flag, a timeless row,
    /// two zones, another field, a state of each kind and none, and a
    /// `track` that is no verb, which declares nothing.
    #[test]
    fn a_timeline_is_the_listing_narrowed() {
        use crate::action::Action;
        use crate::entry::{Entry, Verb};
        use crate::time::chrono_compat;
        use crate::time::DatumTime;
        use jiff::SignedDuration;
        use serde_json::json;

        let db = Db::open_in_memory().unwrap();
        let base: Timestamp = "2026-01-01T00:00:00Z".parse().unwrap();
        let at = |min: i64, offset_minutes: i32, zone: Option<&str>| {
            DatumTime::from_stored(
                chrono_compat::utc(base + SignedDuration::from_mins(min)),
                offset_minutes,
                zone,
            )
            .with_uncertainty((min == 20).then(|| "PT1M".into()))
        };
        let utc = |min| Some(at(min, 0, Some("UTC")));
        let chicago = |min| Some(at(min, -300, Some("America/Chicago")));
        let data = json!({ "note": "x".repeat(5000), "nested": { "a": [1, 2] } });
        let row = |field: &str, state: Option<JsonValue>, time, client: &str| {
            let verb = state.as_ref().map_or(Verb::Point, |_| Verb::Switch);
            Entry::new(field, verb, state, Some(data.clone()), time, None, client)
        };
        let mut rows = vec![
            crate::track::track_entry("walk", Action::Switch, at(5, 0, None), "d1"),
            row("walk", Some(json!("a")), utc(10), "d1"),
            row("run", Some(json!(1)), utc(15), "d1"),
            row("walk", Some(json!(false)), chicago(20), "d2"),
            row("walk", None, Some(at(30, 60, None)), "d2"),
            row("walk", Some(json!("b")), utc(40), "d1"),
            row("walk", None, None, "d1"),
            row("walk", Some(json!("c")), utc(50), "d1"),
            row("walk", Some(json!("d")), utc(60), "d1"),
        ];
        rows[5].extra_metadata = Some(json!({ "flag": true }));
        rows[7].extra_metadata = Some(json!({ "track": 5 }));
        rows[8].extra_metadata = Some(json!({ "track": "nonsense" }));
        for row in &rows {
            db.insert_entry(row).unwrap();
        }

        let narrowed = |e: &Entry| TimelineEntry {
            hid: e.hid.clone(),
            state: e.state.clone(),
            at: e.at.clone(),
            client_id: e.client_id.clone(),
            declaration: crate::track::track_verb(e).is_some(),
        };
        let walk = ListParams {
            fields: vec!["walk".into()],
            ..Default::default()
        };
        let window = |from, to| ListParams {
            metric: TimeMetric::At,
            start_utc: utc(from).map(|t| t.timestamp()),
            end_utc: utc(to).map(|t| t.timestamp()),
            ..walk.clone()
        };
        let all = ListParams {
            include_meta: true,
            ..Default::default()
        };
        let cases = [
            (all.clone(), 9),
            (ListParams::default(), 8),
            (walk.clone(), 7),
            (window(0, 100), 6),
            (window(10, 20), 2),
            (window(30, 30), 1),
            (
                ListParams {
                    limit: Some(3),
                    ..all.clone()
                },
                3,
            ),
            (
                ListParams {
                    limit: Some(3),
                    head: true,
                    reverse: true,
                    ..all
                },
                3,
            ),
        ];
        for (params, count) in cases {
            let listed = db.list_entries(&params).unwrap();
            assert_eq!(listed.len(), count, "{params:?}");
            let timeline = db.list_timeline(&params).unwrap();
            assert_eq!(
                timeline,
                listed.iter().map(narrowed).collect::<Vec<_>>(),
                "{params:?}"
            );
        }
        let declared = db.list_timeline(&walk).unwrap();
        assert_eq!(declared.iter().filter(|e| e.declaration).count(), 1);
    }
}
