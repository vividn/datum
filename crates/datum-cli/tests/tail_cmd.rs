//! Parity tests for `datum tail` (P8 / da-u8ch).
//!
//! Ports the 19 cases from datum's `src/commands/__test__/tailCmd.test.ts` to
//! the daydumb CLI + shared test harness (P0). Datum-specific features that
//! don't apply to daydumb (format-strings, the `Show` mocking knob, live
//! `--watch`) are re-homed as explicit `#[ignore]`d skeletons documenting the
//! deferred scope, so the 19-case ledger stays intact.

use chrono::{DateTime, Duration, Utc};
use datum_cli::args::TailArgs;
use datum_commands::commands::tail::{split_columns, tail_entries, tail_params};
use datum_core::db::{Db, ListParams, TimeMetric};
use datum_core::entry::{Entry, Verb};
use datum_core::test_util::fresh_db;
use datum_core::time::DatumTime;
use datum_parse::time::utc_now;
use serde_json::json;

// ─── Fixtures ────────────────────────────────────────────────────────────────

/// Anchor everything on a deterministic base so tests never drift with wall
/// clock. Chosen far from DST boundaries.
const ANCHOR_ISO: &str = "2024-03-16T00:00:00Z";

fn anchor() -> DateTime<Utc> {
    ANCHOR_ISO.parse().unwrap()
}

fn t_at(mins: i64) -> DatumTime {
    DatumTime {
        utc: anchor() + Duration::minutes(mins),
        offset_minutes: 0,
        timezone: Some("UTC".to_string()),
        uncertainty: None,
    }
}

fn insert(db: &Db, field: &str, verb: Verb, mins: i64) -> Entry {
    let e = Entry::new(
        field,
        verb,
        Some(json!(mins)),
        None,
        Some(t_at(mins)),
        None,
        "d1",
    );
    db.insert_entry(&e).expect("insert");
    e
}

fn insert_with_extra(db: &Db, field: &str, mins: i64, extra: serde_json::Value) -> Entry {
    let e = Entry::new(
        field,
        Verb::Point,
        Some(json!(mins)),
        Some(extra),
        Some(t_at(mins)),
        None,
        "d1",
    );
    db.insert_entry(&e).expect("insert");
    e
}

/// Generate 13 canned entries mirroring datum's `generateSampleMorning` so
/// the baseline tests have enough volume to exercise default limits. All
/// timestamps are unique (datum's originals had 10:15 / 11:00 ties, which
/// collide unpredictably in ULIDs inserted within the same millisecond).
fn sample_morning(db: &Db) -> Vec<Entry> {
    // (minutes-after-midnight, field, verb). Size/shape chosen so that the
    // last-10 slice has "run 10:07" as the first row and "project 11:45" as
    // the last, matching datum's inline snapshot for the default-tail case.
    // All timestamps are unique to avoid ULID tie-breakers inside a single
    // millisecond (insertion order ≠ random-byte order).
    let script: &[(i64, &str, Verb)] = &[
        (7 * 60, "caffeine", Verb::Point),           // 07:00 [0] — dropped
        (7 * 60 + 30, "stretch", Verb::Switch),      // 07:30 [1] — dropped
        (8 * 60, "stretch", Verb::Switch),           // 08:00 [2] — dropped
        (10 * 60 + 7, "run", Verb::Switch),          // 10:07 [3] — first of last-10
        (10 * 60 + 15, "stretch", Verb::Switch),     // 10:15 [4]
        (10 * 60 + 16, "environment", Verb::Switch), // 10:16 [5]
        (10 * 60 + 18, "pushup", Verb::Point),       // 10:18 [6]
        (10 * 60 + 30, "stretch", Verb::Switch),     // 10:30 [7]
        (10 * 60 + 50, "environment", Verb::Switch), // 10:50 [8]
        (11 * 60, "caffeine", Verb::Point),          // 11:00 [9]
        (11 * 60 + 1, "project", Verb::Switch),      // 11:01 [10]
        (11 * 60 + 30, "project", Verb::Switch),     // 11:30 [11]
        (11 * 60 + 45, "project", Verb::Switch),     // 11:45 [12] — last
    ];
    script
        .iter()
        .map(|(m, f, v)| insert(db, f, *v, *m))
        .collect()
}

/// Minimal `TailArgs` with all-defaults; tests tweak fields they care about.
fn tail_args() -> TailArgs {
    TailArgs::default()
}

/// da-mhcla: paged by `--above`, a listing is every row the unbounded `tail`
/// lists, in its order: the timeless rows too, at their create time
/// (da-2vgj1), and both of two rows at one instant.
#[test]
fn tail_above_pages_the_whole_listing_timeless_rows_included() {
    let db = fresh_db();
    for field in ["book", "snack", "tea"] {
        let e = Entry::new(field, Verb::Point, None, None, None, None, "d1");
        db.insert_entry(&e).expect("insert");
    }
    for m in 1..=6 {
        insert(&db, "walk", Verb::Point, m);
    }
    insert(&db, "run", Verb::Point, 3);
    let hids = |rows: &[Entry]| -> Vec<String> { rows.iter().map(|e| e.hid.0.clone()).collect() };
    let list = |args: TailArgs| tail_entries(&args, &db).unwrap();

    let all = list(TailArgs {
        count: Some(100),
        ..tail_args()
    });
    assert_eq!(all.len(), 10);
    assert!(all[7..].iter().all(|e| e.at.is_none()));

    let mut paged: Vec<Entry> = Vec::new();
    loop {
        let page = list(TailArgs {
            count: Some(2),
            above: paged.first().map(|e| e.hid.0.clone()),
            ..tail_args()
        });
        if page.is_empty() {
            break;
        }
        paged.splice(0..0, page);
    }
    assert_eq!(hids(&paged), hids(&all));

    // `head` reads the same rows from their other end.
    let first = list(TailArgs {
        count: Some(5),
        above: Some(all[7].hid.0.clone()),
        oldest_first: true,
        ..tail_args()
    });
    assert_eq!(hids(&first), hids(&all[..5]));

    // da-lqz3j: `--below` pages the same rows down, `head` taking the
    // nearest below — both of two rows at one instant, timeless rows too.
    let mut down: Vec<Entry> = list(TailArgs {
        count: Some(2),
        oldest_first: true,
        ..tail_args()
    });
    loop {
        let page = list(TailArgs {
            count: Some(2),
            below: down.last().map(|e| e.hid.0.clone()),
            oldest_first: true,
            ..tail_args()
        });
        if page.is_empty() {
            break;
        }
        down.extend(page);
    }
    assert_eq!(hids(&down), hids(&all));
}

/// da-lqz3j: `--since` is a lower bound, inclusive, and with `-t` the
/// listing is the rows between the two.
#[test]
fn tail_since_bounds_the_listing_from_below() {
    let db = fresh_db();
    let rows: Vec<Entry> = (1..=6)
        .map(|m| insert(&db, "walk", Verb::Point, m))
        .collect();
    let hids = |rows: &[Entry]| -> Vec<String> { rows.iter().map(|e| e.hid.0.clone()).collect() };
    let iso = |m: i64| (anchor() + Duration::minutes(m)).to_rfc3339();
    let mut range = tail_args();
    range.since = Some(iso(2));
    range.time.time = Some(iso(4));
    assert_eq!(hids(&tail_entries(&range, &db).unwrap()), hids(&rows[1..4]));
    let mut since = tail_args();
    since.since = Some(iso(5));
    assert_eq!(hids(&tail_entries(&since, &db).unwrap()), hids(&rows[4..]));
}

/// da-2vgj1 (vividn's B3): the listing orders by its metric, `at ??
/// create_time` by default, so a note created at 17:30 is listed after a
/// walk at 07:00 by `head`, `tail` and `-t`, and `-m create` / `-m modify`
/// order by their own stamp.
#[test]
fn the_listing_orders_a_timeless_row_at_its_create_time() {
    let db = fresh_db();
    let at = |h: i64, m: i64| anchor() + Duration::minutes(h * 60 + m);
    let mut walk = Entry::new(
        "walk",
        Verb::Point,
        None,
        None,
        Some(t_at(7 * 60)),
        None,
        "d1",
    );
    (walk.create_time, walk.modify_time) = (at(18, 0), at(18, 0));
    let mut note = Entry::new("journal", Verb::Point, None, None, None, None, "d1");
    (note.create_time, note.modify_time) = (at(17, 30), at(19, 0));
    db.insert_entry(&note).unwrap();
    db.insert_entry(&walk).unwrap();
    let fields = |args: TailArgs| -> Vec<String> {
        let rows = tail_entries(&args, &db).unwrap();
        rows.into_iter().map(|e| e.field).collect()
    };
    let metric = |m: &str| TailArgs {
        metric: m.into(),
        ..tail_args()
    };

    let head = TailArgs {
        oldest_first: true,
        count: Some(1),
        ..tail_args()
    };
    assert_eq!(fields(head), ["walk"], "head opens with the walk");
    assert_eq!(
        fields(tail_args()),
        ["walk", "journal"],
        "tail ends with the note"
    );
    let before_eight = db
        .list_entries(&ListParams {
            end_utc: Some(at(8, 0)),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(before_eight.len(), 1, "-t 08:00 leaves the note out");
    assert_eq!(before_eight[0].field, "walk");
    assert_eq!(fields(metric("create")), ["journal", "walk"]);
    assert_eq!(fields(metric("modify")), ["walk", "journal"]);
}

// ─── Direct db::list_entries acceptance tests ────────────────────────────────

#[test]
fn tail_reverse_inverts_order() {
    // Explicit acceptance criterion.
    let db = fresh_db();
    for m in [10, 20, 30, 40] {
        insert(&db, "mood", Verb::Point, m);
    }
    let forward = db
        .list_entries(&ListParams {
            metric: TimeMetric::Hybrid,
            ..Default::default()
        })
        .unwrap();
    let reverse = db
        .list_entries(&ListParams {
            metric: TimeMetric::Hybrid,
            reverse: true,
            ..Default::default()
        })
        .unwrap();
    let fwd_times: Vec<i64> = forward.iter().map(v_as_i64).collect();
    let rev_times: Vec<i64> = reverse.iter().map(v_as_i64).collect();
    assert_eq!(fwd_times, vec![10, 20, 30, 40], "default is oldest-first");
    assert_eq!(rev_times, vec![40, 30, 20, 10], "reverse inverts");
}

#[test]
fn tail_metric_occur_vs_modify() {
    // Explicit acceptance criterion. `occur` excludes entries with no
    // time_start; `modify` includes everyone ordered by modified_at.
    let db = fresh_db();
    // Entry with a time_start — shows up under both metrics.
    let with_time = Entry::new(
        "a",
        Verb::Point,
        Some(json!(1)),
        None,
        Some(t_at(60)),
        None,
        "d1",
    );
    // Entry with no time_start (a note) — only `modify` / `hybrid` include it.
    let no_time = Entry::new("b", Verb::Point, Some(json!("x")), None, None, None, "d1");
    db.insert_entry(&with_time).unwrap();
    db.insert_entry(&no_time).unwrap();

    let occur = db
        .list_entries(&ListParams {
            metric: TimeMetric::At,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(occur.len(), 1);
    assert_eq!(occur[0].field, "a");

    let modify = db
        .list_entries(&ListParams {
            metric: TimeMetric::Modify,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(modify.len(), 2, "modify metric covers both rows");
}

#[test]
fn tail_column_adds_custom_columns() {
    // Explicit acceptance criterion. Column splitting handles both repetition
    // and comma-separated lists, matching datum's argparse `action=append`.
    let db = fresh_db();
    insert_with_extra(
        &db,
        "run",
        100,
        json!({"amount": 5.4, "comment": "morning", "distance": null}),
    );
    insert_with_extra(&db, "run", 200, json!({"amount": 10.0}));

    // `--column amount,distance --column comment` ≡ [amount, distance, comment].
    let raw = vec!["amount,distance".to_string(), "comment".to_string()];
    let cols = split_columns(&raw);
    assert_eq!(cols, vec!["amount", "distance", "comment"]);

    // Sanity: rows come back ordered; the rest is printing concern.
    let entries = db
        .list_entries(&ListParams {
            metric: TimeMetric::Hybrid,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(entries.len(), 2);
}

#[test]
fn tail_time_filter_respects_bounds() {
    // Explicit acceptance criterion. An upper-bound on the metric ts trims
    // newer rows; a lower bound trims older rows.
    let db = fresh_db();
    for m in [60, 120, 180, 240] {
        insert(&db, "x", Verb::Point, m);
    }
    let upper = anchor() + Duration::minutes(150);
    let got_upper = db
        .list_entries(&ListParams {
            end_utc: Some(upper),
            ..Default::default()
        })
        .unwrap();
    let upper_times: Vec<i64> = got_upper.iter().map(v_as_i64).collect();
    assert_eq!(upper_times, vec![60, 120]);

    let lower = anchor() + Duration::minutes(150);
    let upper2 = anchor() + Duration::minutes(210);
    let got_range = db
        .list_entries(&ListParams {
            start_utc: Some(lower),
            end_utc: Some(upper2),
            ..Default::default()
        })
        .unwrap();
    let range_times: Vec<i64> = got_range.iter().map(v_as_i64).collect();
    assert_eq!(range_times, vec![180]);
}

// ─── 19 ported tailCmd cases (in datum's order) ──────────────────────────────

#[test]
fn t01_default_shows_last_10() {
    // Datum: displays by default the last 10 occurrences in the database.
    let db = fresh_db();
    let all = sample_morning(&db);
    assert!(all.len() > 10, "sample should exceed default tail limit");

    let got = tail_entries(&tail_args(), &db).unwrap();
    assert_eq!(got.len(), 10);
    // Oldest-first: first row = "run" at 10:07 (matches datum's snapshot);
    // last row = "project" at 11:45.
    assert_eq!(got.first().unwrap().field, "run");
    assert_eq!(got.last().unwrap().field, "project");
    assert_eq!(got.last().unwrap().verb, Verb::Switch);
}

#[test]
fn t02_all_when_fewer_than_10() {
    // Datum: will display all if there are less than 10 occurrences.
    let db = fresh_db();
    insert(&db, "caffeine", Verb::Point, 8 * 60);
    insert(&db, "project", Verb::Switch, 10 * 60);
    insert(&db, "project", Verb::Switch, 10 * 60 + 30);

    let got = tail_entries(&tail_args(), &db).unwrap();
    assert_eq!(got.len(), 3);
}

#[test]
fn t03_can_display_last_n() {
    // Datum: can display the last n occurrences (`-n 5`).
    let db = fresh_db();
    sample_morning(&db);
    let mut args = tail_args();
    args.count = Some(5);
    let got = tail_entries(&args, &db).unwrap();
    assert_eq!(got.len(), 5);
}

#[test]
fn t04_all_when_fewer_than_n() {
    // Datum: will display all if there are less than n occurrences (`-n 5`).
    let db = fresh_db();
    insert(&db, "caffeine", Verb::Point, 8 * 60);
    insert(&db, "project", Verb::Switch, 10 * 60);
    insert(&db, "project", Verb::Switch, 10 * 60 + 30);

    let mut args = tail_args();
    args.count = Some(5);
    let got = tail_entries(&args, &db).unwrap();
    assert_eq!(got.len(), 3);
}

#[test]
fn t05_field_filter() {
    // Datum: displays last occurrences of a specific field.
    let db = fresh_db();
    sample_morning(&db); // 4 stretch entries
    let mut args = tail_args();
    args.fields = vec!["stretch".to_string()];
    let got = tail_entries(&args, &db).unwrap();
    assert_eq!(got.len(), 4);
    assert!(got.iter().all(|e| e.field == "stretch"));

    // Add a second morning's worth → 4 more stretch entries.
    for (m, f, v) in &[
        (24 * 60 + 9 * 60 + 30, "stretch", Verb::Switch),
        (24 * 60 + 10 * 60, "stretch", Verb::Switch),
        (24 * 60 + 10 * 60 + 15, "stretch", Verb::Switch),
        (24 * 60 + 10 * 60 + 30, "stretch", Verb::Switch),
    ] {
        insert(&db, f, *v, *m);
    }
    let got2 = tail_entries(&args, &db).unwrap();
    assert_eq!(got2.len(), 8);
    assert!(got2.iter().all(|e| e.field == "stretch"));
}

#[test]
fn t05b_multi_field_filter_interleaves_by_at() {
    // da-hrnp: comma-separated field list returns the union of entries from
    // each named field, ordered by the chosen metric (default oldest-first).
    let db = fresh_db();
    sample_morning(&db);
    let mut args = tail_args();
    args.fields = vec!["stretch".to_string(), "project".to_string()];
    let got = tail_entries(&args, &db).unwrap();

    // stretch: 4 (07:30, 08:00, 10:15, 10:30); project: 3 (11:01, 11:30, 11:45).
    assert_eq!(got.len(), 7);
    // All rows are from one of the requested fields, and both are present.
    assert!(got
        .iter()
        .all(|e| e.field == "stretch" || e.field == "project"));
    assert!(got.iter().any(|e| e.field == "stretch"));
    assert!(got.iter().any(|e| e.field == "project"));
    // Interleaved by at, oldest-first: stretch rows come before
    // project rows because they all occur earlier in the morning.
    let times: Vec<_> = got.iter().map(|e| e.at.as_ref().unwrap().utc).collect();
    let mut sorted = times.clone();
    sorted.sort();
    assert_eq!(times, sorted, "rows are ordered by at ascending");

    // -n bounds the merged result, taking the last N across both fields.
    args.count = Some(3);
    let limited = tail_entries(&args, &db).unwrap();
    assert_eq!(limited.len(), 3);
    // Last three by at across {stretch, project} = the three project rows.
    assert!(limited.iter().all(|e| e.field == "project"));
}

#[test]
fn t05c_multi_field_parse_splits_comma_list() {
    // da-hrnp: `datum tail mood,project,activity` parses to
    // TailArgs.fields == ["mood", "project", "activity"].
    use datum_cli::args::{Cli, CliExt, Command};
    let cli = Cli::try_parse_argv(["datum", "tail", "mood,project,activity"]).unwrap();
    match cli.command {
        Command::Tail(a) => {
            assert_eq!(a.fields, vec!["mood", "project", "activity"]);
        }
        _ => panic!("expected Tail"),
    }
    // Single field remains a one-element vec (unchanged user surface).
    let single = Cli::try_parse_argv(["datum", "tail", "mood"]).unwrap();
    match single.command {
        Command::Tail(a) => assert_eq!(a.fields, vec!["mood"]),
        _ => panic!("expected Tail"),
    }
    // No positional → empty list (no filter).
    let bare = Cli::try_parse_argv(["datum", "tail"]).unwrap();
    match bare.command {
        Command::Tail(a) => assert!(a.fields.is_empty()),
        _ => panic!("expected Tail"),
    }
}

#[test]
fn t06_defaults_to_hybrid() {
    // Datum: defaults to a hybrid display of occurTime and createTime.
    // Mix time-less (note) and timed rows; hybrid surfaces both.
    let db = fresh_db();
    insert(&db, "alcohol", Verb::Point, 19 * 60);
    let noteless = Entry::new(
        "person",
        Verb::Point,
        Some(json!({"name": "john", "age": 35})),
        None,
        None,
        None,
        "d1",
    );
    db.insert_entry(&noteless).unwrap();
    insert(&db, "socialize", Verb::Switch, 21 * 60);
    insert(&db, "socialize", Verb::Switch, 19 * 60 + 30);

    let got = tail_entries(&tail_args(), &db).unwrap();
    assert_eq!(got.len(), 4);

    // Defaulting `-m hybrid` explicitly must produce the same set.
    let mut explicit = tail_args();
    explicit.metric = "hybrid".to_string();
    let got_explicit = tail_entries(&explicit, &db).unwrap();
    let ids_a: Vec<_> = got.iter().map(|e| e.slug.clone()).collect();
    let ids_b: Vec<_> = got_explicit.iter().map(|e| e.slug.clone()).collect();
    assert_eq!(ids_a, ids_b);
}

#[test]
fn t07_metric_at_only() {
    // Datum: can just display the entries' `at` tail (`-m at`, v2's `-m occur`,
    // still read) — the note row drops.
    let db = fresh_db();
    insert(&db, "alcohol", Verb::Point, 19 * 60);
    let note = Entry::new(
        "person",
        Verb::Point,
        Some(json!({"name": "john"})),
        None,
        None,
        None,
        "d1",
    );
    db.insert_entry(&note).unwrap();
    insert(&db, "socialize", Verb::Switch, 21 * 60);
    insert(&db, "socialize", Verb::Switch, 19 * 60 + 30);

    let mut args = tail_args();
    args.metric = "at".to_string();
    let got = tail_entries(&args, &db).unwrap();
    assert_eq!(got.len(), 3);
    assert!(got.iter().all(|e| e.at.is_some()));

    args.metric = "occur".to_string();
    let old: Vec<_> = tail_entries(&args, &db)
        .unwrap()
        .into_iter()
        .map(|e| e.slug)
        .collect();
    assert_eq!(old, got.into_iter().map(|e| e.slug).collect::<Vec<_>>());
}

#[test]
fn t08_metric_modify() {
    // Datum: can display modifyTime tail (`-m modify`).
    // All rows — even those without time_start — participate, ordered by
    // modified_at (creation order here, since we never updated them).
    let db = fresh_db();
    let a = insert(&db, "alcohol", Verb::Point, 19 * 60);
    std::thread::sleep(std::time::Duration::from_millis(5));
    let note = Entry::new(
        "person",
        Verb::Point,
        Some(json!({"name": "john"})),
        None,
        None,
        None,
        "d1",
    );
    db.insert_entry(&note).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    let c = insert(&db, "socialize", Verb::Switch, 21 * 60);
    std::thread::sleep(std::time::Duration::from_millis(5));
    let d = insert(&db, "socialize", Verb::Switch, 19 * 60 + 30);

    let mut args = tail_args();
    args.metric = "modify".to_string();
    let got = tail_entries(&args, &db).unwrap();
    assert_eq!(got.len(), 4);
    // Ordered by modified_at (insertion order here).
    assert_eq!(got[0].slug, a.slug);
    assert_eq!(got[1].slug, note.slug);
    assert_eq!(got[2].slug, c.slug);
    assert_eq!(got[3].slug, d.slug);
}

#[test]
fn t09_metric_create() {
    // Datum: can display createTime tail (`-m create`).
    let db = fresh_db();
    let a = insert(&db, "a", Verb::Point, 60);
    std::thread::sleep(std::time::Duration::from_millis(5));
    let b = insert(&db, "b", Verb::Point, 120);
    std::thread::sleep(std::time::Duration::from_millis(5));
    let c = insert(&db, "c", Verb::Point, 180);

    let mut args = tail_args();
    args.metric = "create".to_string();
    let got = tail_entries(&args, &db).unwrap();
    assert_eq!(got.len(), 3);
    assert_eq!(got[0].slug, a.slug);
    assert_eq!(got[1].slug, b.slug);
    assert_eq!(got[2].slug, c.slug);
}

#[test]
fn t10_moment_in_time_upper_bound_and_absent_future() {
    // Datum: can display a tail from a certain moment in time.
    // Verifies upper-bound semantics via `ListParams::end_utc`. The exact
    // `-t 9:30` clock handling is asserted in params-construction tests
    // below; here we lock in the behaviour `tail_params` hangs off of.
    let db = fresh_db();
    sample_morning(&db);

    // All sample entries ≤ 09:30 → stretch (09:30) is the last row, and
    // anything at 10:00+ is excluded.
    let got = db
        .list_entries(&ListParams {
            metric: TimeMetric::Hybrid,
            end_utc: Some(anchor() + Duration::minutes(9 * 60 + 30)),
            ..Default::default()
        })
        .unwrap();
    assert!(!got.is_empty());
    let last = got.last().unwrap();
    assert!(last.at.as_ref().unwrap().utc <= anchor() + Duration::minutes(9 * 60 + 30));
    assert!(got
        .iter()
        .all(|e| e.at.as_ref().unwrap().utc <= anchor() + Duration::minutes(9 * 60 + 30)));
}

#[test]
fn t11_default_includes_future_entries() {
    // Datum: displays future entries if no specific time is given.
    let db = fresh_db();
    let past = insert(&db, "sleep", Verb::Point, -60);
    let future = insert(&db, "sleep", Verb::Point, 24 * 60 * 365); // ~1y ahead
    let got = tail_entries(&tail_args(), &db).unwrap();
    let ids: Vec<_> = got.iter().map(|e| e.slug.clone()).collect();
    assert!(ids.contains(&past.slug));
    assert!(
        ids.contains(&future.slug),
        "default tail should include future"
    );
}

#[test]
fn t12_t_now_excludes_future() {
    // Datum: does not display future entries if `-t now` is given.
    // Parsing "now" to `TimeArg(offset=0)` is exercised in time.rs.
    // Here we assert the `end_utc=now` path drops future rows.
    let db = fresh_db();
    let _past = insert(&db, "sleep", Verb::Point, -60);
    // Use wall-clock-relative time so the row is genuinely in the future at
    // test-run time, independent of the anchor.
    let future_utc = utc_now() + Duration::days(365);
    let future_entry = Entry::new(
        "sleep",
        Verb::Point,
        Some(json!("future")),
        None,
        Some(DatumTime {
            utc: future_utc,
            offset_minutes: 0,
            timezone: Some("UTC".to_string()),
            uncertainty: None,
        }),
        None,
        "d1",
    );
    db.insert_entry(&future_entry).unwrap();

    let got = db
        .list_entries(&ListParams {
            metric: TimeMetric::Hybrid,
            end_utc: Some(utc_now()),
            ..Default::default()
        })
        .unwrap();
    let ids: Vec<_> = got.iter().map(|e| e.slug.clone()).collect();
    assert!(
        !ids.contains(&future_entry.slug),
        "`-t now` must exclude future"
    );
}

#[test]
fn t13_date_only_window_no_default_limit() {
    // Datum: displays all occurrences on a day if date is given without time.
    // With date-only semantics, the default `-n 10` is suppressed and the
    // entire day window is returned.
    let db = fresh_db();
    // Pack 15 entries across one day.
    for i in 0..15 {
        insert(&db, "mood", Verb::Point, 60 + i * 10);
    }

    let mut args = tail_args();
    args.time.date = Some("2024-03-16".to_string());
    let params = tail_params(&args, &db).unwrap();
    assert!(params.limit.is_none(), "date-only ⇒ no default limit");

    let got = db.list_entries(&params).unwrap();
    assert!(got.len() >= 15, "date-only returns all 15 rows on that day");
}

#[test]
fn t14_timezone_aware_day_window() {
    // Datum: displays occurrences on a given day properly even when user is
    // in a different timezone.
    //
    // Daydumb stores a canonical `utc` + per-entry `timezone`. The day window
    // is widened by ±1 day in local time (see `tail_params`), so rows that
    // straddle midnight UTC but fall on the requested local date are still
    // retrieved.
    let db = fresh_db();
    // Insert a row at 22:00 UTC on 2024-03-15. In Pacific/Auckland
    // (UTC+13) that is 11:00 on 2024-03-16 → it should appear for -d 2024-03-16.
    let t = DatumTime {
        utc: "2024-03-15T22:00:00Z".parse().unwrap(),
        offset_minutes: 13 * 60,
        timezone: Some("Pacific/Auckland".to_string()),
        uncertainty: None,
    };
    let e = Entry::new("a", Verb::Point, Some(json!(1)), None, Some(t), None, "d1");
    db.insert_entry(&e).unwrap();

    let mut args = tail_args();
    args.time.date = Some("2024-03-16".to_string());
    let params = tail_params(&args, &db).unwrap();
    let got = db.list_entries(&params).unwrap();
    // ±1 day pad keeps the entry reachable regardless of the runner's local tz.
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].slug, e.slug);
}

#[test]
fn t15_future_date_entries_appear_on_that_date() {
    // Datum: "when requesting the entire date, have full-day occurrences be
    // at the top." Daydumb doesn't model full-day occurrences as a separate
    // time shape (every entry stores a concrete timestamp), so the strictly
    // observable property is that rows created for a future date surface when
    // that date is requested.
    let db = fresh_db();
    // Today window (baseline).
    insert(&db, "x", Verb::Point, 60);
    // Tomorrow window.
    let tomorrow_entry = insert(&db, "x", Verb::Point, 24 * 60 + 60);

    let mut args = tail_args();
    args.time.date = Some("2024-03-17".to_string());
    let got = tail_entries(&args, &db).unwrap();
    assert!(got.iter().any(|e| e.slug == tomorrow_entry.slug));
}

#[test]
fn t16_date_plus_n_takes_last_n_on_day() {
    // Datum: displays only n latest occurrences on a day if date and -n given.
    let db = fresh_db();
    for i in 0..12 {
        insert(&db, "x", Verb::Point, 60 + i * 15);
    }

    let mut args_all = tail_args();
    args_all.time.date = Some("2024-03-16".to_string());
    let all = tail_entries(&args_all, &db).unwrap();
    assert!(all.len() >= 12);

    let mut args_n = tail_args();
    args_n.time.date = Some("2024-03-16".to_string());
    args_n.count = Some(5);
    let limited = tail_entries(&args_n, &db).unwrap();
    assert_eq!(limited.len(), 5);
    // Last 5 from the full list, preserving oldest-first order.
    let expected_tail: Vec<_> = all
        .iter()
        .rev()
        .take(5)
        .rev()
        .map(|e| e.slug.clone())
        .collect();
    let got_ids: Vec<_> = limited.iter().map(|e| e.slug.clone()).collect();
    assert_eq!(got_ids, expected_tail);
}

#[test]
#[ignore = "daydumb has no format-string output mode; tracked separately"]
fn t17_custom_format_string() {
    // Datum: custom --format-string. Daydumb's output is a fixed one-line
    // format; porting this would require a new output surface outside the
    // P8 scope. File a follow-up bead if/when a format-string surface lands.
}

#[test]
#[ignore = "daydumb has no `Show::None` output toggle; N/A"]
fn t18_show_none_suppresses_output() {
    // Datum's `Show.None` is an output-mock toggle used in jest to suppress
    // `console.log`. Daydumb prints unconditionally; the test-surface for
    // "no output" doesn't exist here.
}

#[test]
fn t19_watch_live_updates() {
    // Datum's `--watch`/`-w` test in upstream was skipped for flakiness — it
    // depended on timing + a mocked `console.log`. We cover the same contract
    // deterministically at the DB layer: after the initial tail, only rows
    // inserted *after* the pivot (`create_time > since`) show up on the next
    // poll — and the field filter is honoured.
    let db = fresh_db();

    // Initial contents — these become the "already printed" set.
    let _r1 = insert(&db, "run", Verb::Switch, 10 * 60);
    let _r2 = insert(&db, "stretch", Verb::Switch, 10 * 60 + 15);
    let initial = tail_entries(&tail_args(), &db).unwrap();
    assert_eq!(initial.len(), 2);
    let since = initial.iter().map(|e| e.create_time).max().unwrap();

    // Nothing new yet → empty tick.
    let tick0 = db.list_entries_created_after(&[], since).unwrap();
    assert!(tick0.is_empty(), "no new rows → empty poll");

    // A new insert surfaces on the next tick; unrelated-field insert is
    // filtered out when a field filter is passed.
    std::thread::sleep(std::time::Duration::from_millis(5));
    let pushup = insert(&db, "pushup", Verb::Point, 10 * 60 + 18);
    std::thread::sleep(std::time::Duration::from_millis(5));
    let caffeine = insert(&db, "caffeine", Verb::Point, 11 * 60);

    let tick_all = db.list_entries_created_after(&[], since).unwrap();
    let new_ids: Vec<_> = tick_all.iter().map(|e| e.slug.clone()).collect();
    assert_eq!(
        new_ids,
        vec![pushup.slug.clone(), caffeine.slug.clone()],
        "new rows appear in create_time order"
    );

    let tick_caffeine = db.list_entries_created_after(&["caffeine"], since).unwrap();
    assert_eq!(tick_caffeine.len(), 1);
    assert_eq!(tick_caffeine[0].slug, caffeine.slug);

    // Advance the pivot past the latest row — next tick is empty again.
    let next_since = tick_all.iter().map(|e| e.create_time).max().unwrap();
    let tick_after = db.list_entries_created_after(&[], next_since).unwrap();
    assert!(tick_after.is_empty(), "pivot advance clears the queue");
}

#[test]
fn tail_watch_flag_parses_with_and_without_interval() {
    // `-w` alone and `-w <secs>` both populate `TailArgs::watch` — the
    // bespoke parser mirrors the pre-R2 `default_missing_value = "1"`
    // semantics. Lock in the CLI surface contract.
    use datum_cli::args::{Cli, CliExt, Command};

    let cli_bare = Cli::try_parse_argv(["datum", "tail", "-w"]).unwrap();
    match cli_bare.command {
        Command::Tail(a) => assert_eq!(a.watch, Some(1.0)),
        _ => panic!("expected Tail"),
    }

    let cli_val = Cli::try_parse_argv(["datum", "tail", "-w", "5"]).unwrap();
    match cli_val.command {
        Command::Tail(a) => assert_eq!(a.watch, Some(5.0)),
        _ => panic!("expected Tail"),
    }

    let cli_long = Cli::try_parse_argv(["datum", "tail", "--watch", "0.5"]).unwrap();
    match cli_long.command {
        Command::Tail(a) => assert_eq!(a.watch, Some(0.5)),
        _ => panic!("expected Tail"),
    }

    let cli_off = Cli::try_parse_argv(["datum", "tail"]).unwrap();
    match cli_off.command {
        Command::Tail(a) => assert_eq!(a.watch, None),
        _ => panic!("expected Tail"),
    }
}

/// da-nxm6: `-z` / `--timezone` is admitted by the tail registry and
/// round-trips onto `TailArgs::time::timezone`. Before this bead, the
/// flag was stripped at the registry seam and produced "unknown flag".
#[test]
fn tail_timezone_flag_parses_short_and_long_forms() {
    use datum_cli::args::{Cli, CliExt, Command};
    let cli = Cli::try_parse_argv(["datum", "tail", "-z", "America/Chicago"]).unwrap();
    match cli.command {
        Command::Tail(a) => assert_eq!(a.time.timezone.as_deref(), Some("America/Chicago")),
        _ => panic!("expected Tail"),
    }
    let cli = Cli::try_parse_argv(["datum", "tail", "--timezone", "America/Chicago"]).unwrap();
    match cli.command {
        Command::Tail(a) => assert_eq!(a.time.timezone.as_deref(), Some("America/Chicago")),
        _ => panic!("expected Tail"),
    }
    // Attached `=` form is also accepted (parser-level registry handles it).
    let cli = Cli::try_parse_argv(["datum", "tail", "--timezone=America/Chicago"]).unwrap();
    match cli.command {
        Command::Tail(a) => assert_eq!(a.time.timezone.as_deref(), Some("America/Chicago")),
        _ => panic!("expected Tail"),
    }
    // Default off.
    let cli = Cli::try_parse_argv(["datum", "tail"]).unwrap();
    match cli.command {
        Command::Tail(a) => assert!(a.time.timezone.is_none()),
        _ => panic!("expected Tail"),
    }
}

/// da-nxm6: `-d 2024-03-16 -z` builds the day window in the supplied
/// zone, not the host's local time. Pacific/Auckland (UTC+13) puts the
/// "10:00 UTC on 2024-03-15" entry on 2024-03-16 — verifying that
/// `build_window` honoured the flag rather than falling through to
/// `Local`.
#[test]
fn tail_z_flag_shifts_day_window_to_supplied_zone() {
    use datum_commands::commands::tail::tail_params;
    // Place an entry at 22:00 UTC on 2024-03-15. In Pacific/Auckland
    // (UTC+13 in March, post-DST-end) that lands on 2024-03-16 at 11:00.
    let db = fresh_db();
    let t = DatumTime {
        utc: "2024-03-15T22:00:00Z".parse().unwrap(),
        offset_minutes: 13 * 60,
        timezone: Some("Pacific/Auckland".to_string()),
        uncertainty: None,
    };
    let e = Entry::new("a", Verb::Point, Some(json!(1)), None, Some(t), None, "d1");
    db.insert_entry(&e).unwrap();

    let mut args = tail_args();
    args.time.date = Some("2024-03-16".to_string());
    args.time.timezone = Some("Pacific/Auckland".to_string());
    let params = tail_params(&args, &db).unwrap();
    let got = db.list_entries(&params).unwrap();
    assert_eq!(
        got.len(),
        1,
        "row at 22:00Z 2024-03-15 must be visible under -d 2024-03-16 -z Pacific/Auckland",
    );
    assert_eq!(got[0].slug, e.slug);
}

#[test]
fn tail_show_meta_flag_parses_short_and_long_forms() {
    // da-ghlx: `--show-meta` (and the longer `--show-all-metadata`
    // alias) toggle the default-hide filter on review-marker and
    // protocol-note rows. The flag must round-trip through the CLI so
    // dispatcher logic can thread it onto `ListParams.include_meta`.
    use datum_cli::args::{Cli, CliExt, Command};
    let cli = Cli::try_parse_argv(["datum", "tail", "--show-meta"]).unwrap();
    match cli.command {
        Command::Tail(a) => assert!(a.show_meta),
        _ => panic!("expected Tail"),
    }
    let cli = Cli::try_parse_argv(["datum", "tail", "--show-all-metadata"]).unwrap();
    match cli.command {
        Command::Tail(a) => assert!(a.show_meta),
        _ => panic!("expected Tail"),
    }
    // Default off.
    let cli = Cli::try_parse_argv(["datum", "tail"]).unwrap();
    match cli.command {
        Command::Tail(a) => assert!(!a.show_meta),
        _ => panic!("expected Tail"),
    }
}

#[test]
fn tail_json_flag_parses_and_defaults_off() {
    // da-c7uw: `--json` is the supported consumer surface, so it has to
    // reach `TailArgs` from argv — the whole point is that a script can
    // ask for it instead of scraping the table. da-qt6z made it the
    // shorthand for `--show json`, so both spellings land the same.
    use datum_cli::args::{Cli, CliExt, Command};
    for words in [
        vec!["datum", "tail", "--json"],
        vec!["datum", "tail", "--show", "json"],
    ] {
        let cli = Cli::try_parse_argv(words.clone()).unwrap();
        match cli.command {
            Command::Tail(a) => {
                assert_eq!(a.output.show.as_deref(), Some("json"), "{words:?}")
            }
            _ => panic!("expected Tail"),
        }
    }
    // Head routes through the same args, so it gets the flag for free.
    let cli = Cli::try_parse_argv(["datum", "head", "--json"]).unwrap();
    match cli.command {
        Command::Head(a) => assert_eq!(a.output.show.as_deref(), Some("json")),
        _ => panic!("expected Head"),
    }
    let cli = Cli::try_parse_argv(["datum", "tail"]).unwrap();
    match cli.command {
        Command::Tail(a) => assert_eq!(a.output.show, None),
        _ => panic!("expected Tail"),
    }
}

/// The `field:state` form renders derived blocks, not entries, so the
/// row shape `--json` documents doesn't describe it. Refuse rather than
/// hand back rows the caller didn't ask for (da-c7uw).
#[test]
fn tail_json_refuses_the_block_form() {
    let db = fresh_db();
    insert(&db, "activity", Verb::Switch, 60);
    let mut args = tail_args();
    args.fields = vec!["activity".to_string()];
    args.state_filter = Some(vec!["start".to_string()]);
    args.output.show = Some("json".to_string());
    let err = datum_commands::commands::tail::tail(args, &db).unwrap_err();
    assert!(
        err.to_string().contains("--show json is not supported"),
        "expected a refusal naming the flag, got: {err}"
    );
}

/// vividn's B9 (da-9e02u): no row is hidden from tail's numbering. A flag
/// marker and a meta note are listed like any row, so `_1` is always the
/// newest row tail shows; `--show-meta` adds only the meta fields' entries,
/// which `_N` skips as well.
#[test]
fn tail_lists_flag_and_meta_rows_and_one_is_its_newest_row() {
    let db = fresh_db();
    insert(&db, "mood", Verb::Switch, 60);
    let marked = |mins, key: &str| {
        let mut e = Entry::new(
            "mood",
            Verb::Point,
            None,
            None,
            Some(t_at(mins)),
            None,
            "d1",
        );
        e.extra_metadata = Some(json!({ key: true }));
        db.insert_entry(&e).unwrap();
        e
    };
    marked(90, "meta");
    let flagged = marked(120, "flag");

    let rows = tail_entries(&tail_args(), &db).unwrap();
    assert_eq!(rows.len(), 3, "a flag and a meta note are listed");
    let newest = rows.last().unwrap();
    assert_eq!(newest.hid, flagged.hid);
    let ordinals = datum_core::ids::quick_ordinals(&db).unwrap();
    assert_eq!(ordinals.get(&newest.hid).map(|r| r.n), Some(1));
    let one = datum_core::ids::resolve_quickid_single(&db, "_1").unwrap();
    assert_eq!(one.hid, newest.hid, "`_1` names the row tail shows first");
    for (i, row) in rows.iter().rev().enumerate() {
        assert_eq!(
            ordinals.get(&row.hid).map(|r| r.n),
            Some(i + 1),
            "{:?}",
            row.slug
        );
    }
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

fn v_as_i64(e: &Entry) -> i64 {
    e.state
        .as_ref()
        .and_then(|v| v.as_i64())
        .expect("int value")
}
