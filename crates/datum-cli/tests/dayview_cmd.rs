//! `datum dayview` CLI tests (datum-parity multi-day visualization).

use crate::common;

use chrono::Utc;
use common::run_cli;
use datum_core::entry::Verb;
use datum_core::test_util::{entry_builder, freeze_time, fresh_db};
use datum_core::time::{DatumTime, Zone};
use datum_parse::time::chrono_compat::{civil, read_as_utc, timestamp, utc};
use datum_parse::time::{add_days, utc_now};

/// UTC's date `days_back` days ago.
fn utc_date(days_back: i64) -> jiff::civil::Date {
    add_days(civil(&DatumTime::now().utc()).date(), -days_back)
}

/// Noon UTC `days_back` days ago. `time_start_utc` stamps a fixture `UTC`,
/// and dayview cuts its days, today among them, on the clock the record is
/// kept by (da-1v9gp): noon on the host's date is off UTC's today wherever
/// the two dates differ, as for two hours after a Berlin summer midnight
/// (da-indmg).
fn noon_utc(days_back: i64) -> chrono::DateTime<Utc> {
    read_as_utc(utc_date(days_back).at(12, 0, 0, 0))
}

#[test]
fn dayview_writes_svg_to_output() {
    let db = fresh_db();

    let noon = noon_utc(0);
    entry_builder("workout")
        .verb(Verb::Switch)
        .time_start_utc(timestamp(noon))
        .time_end_utc(timestamp(noon + chrono::Duration::hours(1)))
        .insert(&db);

    let tmp = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();

    run_cli(
        &[
            "dayview",
            "-o",
            &path,
            "--horizontal",
            "--width",
            "1200",
            "--day-height",
            "120",
        ],
        &db,
    )
    .expect("dayview dispatch");

    let svg = std::fs::read_to_string(&path).expect("read svg");
    // .svg output is wrapped with the XML declaration.
    assert!(svg.starts_with("<?xml"), "expected XML decl, got: {svg}");
    assert!(svg.contains("<svg "));
    assert!(svg.ends_with("</svg>"));
    assert!(svg.contains(r#"data-field="workout""#));
    assert!(svg.contains(r#"class="block""#));
    assert!(svg.contains(r#"width="1200""#));
    // Today's row should have the now-line.
    assert!(svg.contains("current-time-line"));
    // 3-line date label rendered.
    assert!(svg.contains("date-label"));
}

#[test]
fn dayview_json_dumps_layout() {
    let db = fresh_db();

    // Yesterday, drawn with `-d -1`: a state is drawn up to the now-line
    // (da-zxs), so coffee — a Point with a state, which is stored as a
    // switch — logged at today's noon has nothing to draw before noon
    // (da-qicfn).
    let noon = noon_utc(1);
    entry_builder("coffee")
        .verb(Verb::Point)
        .state(serde_json::json!(1))
        .time_start_utc(timestamp(noon))
        .insert(&db);
    entry_builder("workout")
        .verb(Verb::Switch)
        .time_start_utc(timestamp(noon + chrono::Duration::hours(1)))
        .time_end_utc(timestamp(noon + chrono::Duration::hours(2)))
        .insert(&db);

    let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();

    run_cli(&["dayview", "--json", "-d", "-1", "-o", &path], &db).expect("dayview --json dispatch");

    let raw = std::fs::read_to_string(&path).unwrap();
    let json: serde_json::Value = serde_json::from_str(&raw).expect("valid JSON");

    // Top-level shape mirrors datum_layout::dayview::DayviewLayout.
    assert!(json.get("width").is_some());
    assert!(json.get("height").is_some());
    assert!(json.get("days").is_some(), "days array present");
    assert!(json.get("axis_ticks").is_some());
    assert!(json.get("label_font_size").is_some());

    let days = json["days"].as_array().expect("days is array");
    assert_eq!(days.len(), 1, "default one-day window");
    let fields = days[0]["fields"].as_array().expect("day fields is array");
    let names: Vec<&str> = fields
        .iter()
        .map(|f| f["field"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"coffee"));
    assert!(names.contains(&"workout"));

    let axis = json["axis_ticks"].as_array().expect("axis_ticks is array");
    assert_eq!(axis.len(), 25, "25 hourly ticks (00..24 inclusive)");
}

#[test]
fn dayview_n_days_stacks_multiple_rows() {
    let db = fresh_db();

    let noon = noon_utc(0);
    // Three entries, three different days.
    for day_offset in 0..3 {
        let t = noon - chrono::Duration::days(day_offset);
        entry_builder("workout")
            .verb(Verb::Switch)
            .time_start_utc(timestamp(t))
            .time_end_utc(timestamp(t + chrono::Duration::hours(1)))
            .insert(&db);
    }

    // `--n-days` is the old spelling, still read for the argv saved layouts hold.
    for flag in [
        &["--days", "3"][..],
        &["-n", "3"],
        &["--days=3"],
        &["--n-days", "3"],
    ] {
        let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        let path = tmp.path().to_str().unwrap().to_string();
        let mut argv = vec!["dayview", "--json", "-o", &path];
        argv.extend_from_slice(flag);
        run_cli(&argv, &db).unwrap_or_else(|e| panic!("dayview {flag:?}: {e}"));
        let raw = std::fs::read_to_string(&path).unwrap();
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(
            json["days"].as_array().expect("days array").len(),
            3,
            "{flag:?}"
        );
    }

    let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();
    run_cli(&["dayview", "--json", "--days", "3", "-o", &path], &db)
        .expect("dayview --days dispatch");
    let raw = std::fs::read_to_string(&path).unwrap();
    let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let days = json["days"].as_array().expect("days array");

    // Only the most recent day (today) should have the now-line.
    assert!(
        days[0]["now_time_pos"].is_null(),
        "day 0 (oldest) has no now"
    );
    assert!(days[1]["now_time_pos"].is_null(), "day 1 has no now");
    assert!(days[2]["now_time_pos"].is_number(), "day 2 (today) has now");
}

#[test]
fn dayview_horizontal_orientation_round_trips_to_layout() {
    let db = fresh_db();

    let noon = noon_utc(0);
    entry_builder("workout")
        .verb(Verb::Switch)
        .time_start_utc(timestamp(noon))
        .time_end_utc(timestamp(noon + chrono::Duration::hours(1)))
        .insert(&db);

    let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();

    run_cli(&["dayview", "--horizontal", "--json", "-o", &path], &db)
        .expect("dayview --horizontal dispatch");

    let raw = std::fs::read_to_string(&path).unwrap();
    let json: serde_json::Value = serde_json::from_str(&raw).expect("valid JSON");
    assert_eq!(json["orientation"], "horizontal");
}

#[test]
fn dayview_vertical_orientation_explicit_flag() {
    let db = fresh_db();
    let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();
    run_cli(
        &[
            "dayview",
            "--orientation",
            "vertical",
            "--json",
            "-o",
            &path,
        ],
        &db,
    )
    .expect("dayview --orientation vertical dispatch");

    let raw = std::fs::read_to_string(&path).unwrap();
    let json: serde_json::Value = serde_json::from_str(&raw).expect("valid JSON");
    assert_eq!(json["orientation"], "vertical");
}

/// The pivot really re-draws (da-a6guc): over the same db, horizontal is a
/// band wider than tall and vertical a column taller than wide. Reads the
/// SVG's own viewBox, so it fails if `--orientation` stops reaching the
/// renderer, not merely if it stops reaching the layout JSON.
#[test]
fn dayview_orientation_swaps_the_viewbox_shape() {
    let db = fresh_db();
    let view_box = |orientation: &str| {
        let tmp = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
        let path = tmp.path().to_str().unwrap().to_string();
        run_cli(&["dayview", "--orientation", orientation, "-o", &path], &db)
            .expect("dayview dispatch");
        let svg = std::fs::read_to_string(&path).unwrap();
        let vb = svg.split("viewBox=\"").nth(1).expect("a viewBox");
        let dims: Vec<f64> = vb[..vb.find('"').unwrap()]
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        (dims[2], dims[3])
    };
    let (hw, hh) = view_box("horizontal");
    let (vw, vh) = view_box("vertical");
    assert!(hw > hh, "horizontal is {hw}x{hh}, not a wide band");
    assert!(vh > vw, "vertical is {vw}x{vh}, not a tall column");
}

#[test]
fn dayview_skips_empty_fields() {
    // No data at all → no fields anywhere in the layout.
    let db = fresh_db();
    let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();
    run_cli(&["dayview", "--json", "-o", &path], &db).expect("dayview dispatch");

    let raw = std::fs::read_to_string(&path).unwrap();
    let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let days = json["days"].as_array().unwrap();
    assert_eq!(days.len(), 1);
    assert!(
        days[0]["fields"].as_array().unwrap().is_empty(),
        "no empty fields injected"
    );
}

#[test]
fn dayview_html_output_wraps_svg() {
    let db = fresh_db();
    let noon = noon_utc(0);
    entry_builder("workout")
        .verb(Verb::Switch)
        .time_start_utc(timestamp(noon))
        .time_end_utc(timestamp(noon + chrono::Duration::hours(1)))
        .insert(&db);

    let tmp = tempfile::NamedTempFile::with_suffix(".html").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();
    run_cli(&["dayview", "-o", &path], &db).expect("dayview html dispatch");

    let html = std::fs::read_to_string(&path).unwrap();
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("<svg "));
    assert!(html.contains("</svg>"));
}

// ─── da-a8rs: where a block LANDS, not just how wide it is ──────────────
//
// Nothing checked a rendered block's position until this bead: dur-blocks
// drew a whole duration early (`[occur - dur, occur]`) and every existing
// assertion — extent, colour, count — still passed. The arithmetic below
// is the check that was missing: `time_offset / time_axis_extent * 24` is
// the hour a block starts at, and it must be the hour it was logged at.

/// Yesterday's local date, `YYYY-MM-DD`. Both tests below log with `-y`
/// and render that day explicitly: a switch region ends at
/// `min(day_end, now)`, so a band logged "today" has no extent yet when
/// the suite runs before the logged hour. A finished day has no such
/// dependence on the wall clock.
fn yesterday() -> String {
    add_days(DatumTime::now().civil().date(), -1).to_string()
}

/// Render yesterday to JSON and return `(time_axis_extent, blocks)` for
/// `field`, each block as its `(time_offset, time_extent)`.
fn dayview_blocks(db: &datum_core::db::Db, field: &str) -> (f64, Vec<(f64, f64)>) {
    let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();
    let day = yesterday();
    run_cli(
        &[
            "dayview",
            "--start-date",
            &day,
            "--end-date",
            &day,
            "--width",
            "2400",
            "--json",
            "-o",
            &path,
        ],
        db,
    )
    .expect("dayview --json dispatch");
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let axis = json["time_axis_extent"].as_f64().expect("time_axis_extent");
    let blocks = json["days"][0]["fields"]
        .as_array()
        .expect("fields array")
        .iter()
        .find(|f| f["field"].as_str() == Some(field))
        .unwrap_or_else(|| panic!("field {field} rendered"))["blocks"]
        .as_array()
        .expect("blocks array")
        .iter()
        .map(|b| {
            (
                b["time_offset"].as_f64().unwrap(),
                b["time_extent"].as_f64().unwrap(),
            )
        })
        .collect();
    (axis, blocks)
}

/// Hours-from-midnight a pixel offset stands for on a 24-hour axis.
fn hours(px: f64, axis: f64) -> f64 {
    px / axis * 24.0
}

/// `occur nap dur=2h -t 1400` draws [12:00, 14:00) — the nap LASTED two
/// hours up to 14:00. `at` is the block's TRAILING edge and the
/// duration precedes it, the original datum's `durationBlocks` reading
/// and the one `datum_core::state` compiles by (da-zwct).
#[test]
fn dur_block_draws_the_two_hours_before_its_at() {
    let db = fresh_db();
    run_cli(&["occur", "nap", "dur=2h", "-y", "-t", "1400"], &db).expect("occur with dur");

    let (axis, blocks) = dayview_blocks(&db, "nap");
    assert_eq!(blocks.len(), 1, "one block for one dur-bearing entry");
    let (offset, extent) = blocks[0];
    assert!(
        (hours(offset, axis) - 12.0).abs() < 0.02,
        "block starts at 12:00 — two hours before its at — drew at {:.2}:00",
        hours(offset, axis)
    );
    assert!(
        (hours(offset + extent, axis) - 14.0).abs() < 0.02,
        "block ends AT its at 14:00, ended at {:.2}:00",
        hours(offset + extent, axis)
    );
    assert!(
        (hours(extent, axis) - 2.0).abs() < 0.02,
        "block spans 2h, spanned {:.2}h",
        hours(extent, axis)
    );
}

/// A block-switch's following-state band opens where the block ENDS —
/// which under da-zwct is the stored `at` itself. Logged at
/// 09:00 with `dur=1h`, "groggy" held [08:00, 09:00) and the "focused"
/// band runs 09:00 → midnight; the two never overlap.
#[test]
fn block_switch_following_band_opens_at_the_blocks_trailing_edge() {
    let db = fresh_db();
    run_cli(
        &[
            "switch",
            "mood",
            "groggy",
            "following_state=focused",
            "dur=1h",
            "-y",
            "-t",
            "0900",
        ],
        &db,
    )
    .expect("block-switch with dur");

    let (axis, blocks) = dayview_blocks(&db, "mood");
    assert_eq!(blocks.len(), 2, "the block plus its following band");
    let mut spans: Vec<(f64, f64)> = blocks
        .iter()
        .map(|(o, e)| (hours(*o, axis), hours(o + e, axis)))
        .collect();
    spans.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    assert!(
        (spans[0].0 - 8.0).abs() < 0.02 && (spans[0].1 - 9.0).abs() < 0.02,
        "block is [08:00, 09:00), drew [{:.2}, {:.2}]",
        spans[0].0,
        spans[0].1
    );
    assert!(
        (spans[1].0 - 9.0).abs() < 0.02,
        "following band opens at 09:00 — the block's at — opened at {:.2}",
        spans[1].0
    );
    assert!(
        (spans[1].1 - 24.0).abs() < 0.02,
        "the band runs to midnight, ended at {:.2}",
        spans[1].1
    );
}

/// da-zwct, measured the way vividn measured it: log `start posture 4` and
/// look at where the drawing puts it. The block must END on the now-line
/// — the four minutes it lasted lie behind it — where the forward
/// reading drew it running four minutes into the future.
#[test]
fn a_just_logged_dur_block_ends_on_the_now_line() {
    // Midday: in the first four minutes of a day the block would straddle
    // midnight into a day this one-day render does not draw (da-tyggo).
    let _g = freeze_time("2026-09-10T12:00:00");
    let db = fresh_db();
    run_cli(&["start", "posture", "4"], &db).expect("start posture 4");

    let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();
    run_cli(&["dayview", "--width", "2400", "--json", "-o", &path], &db)
        .expect("dayview --json dispatch");
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();

    let axis = json["time_axis_extent"].as_f64().expect("time_axis_extent");
    let day = json["days"]
        .as_array()
        .expect("days array")
        .last()
        .expect("today is the last day rendered");
    let now_pos = day["now_time_pos"]
        .as_f64()
        .expect("today carries the now-line");
    let block = day["fields"]
        .as_array()
        .expect("fields array")
        .iter()
        .find(|f| f["field"].as_str() == Some("posture"))
        .expect("posture rendered")["blocks"]
        .as_array()
        .expect("blocks array")[0]
        .clone();
    let offset = block["time_offset"].as_f64().unwrap();
    let extent = block["time_extent"].as_f64().unwrap();

    // A second's worth of pixels, as slack for float rounding: the clock
    // is frozen, so the entry and the render read the same instant.
    let one_second = axis / (24.0 * 60.0 * 60.0);
    assert!(
        (offset + extent - now_pos).abs() < 2.0 * one_second,
        "the block must END on the now-line: ends at {}, now-line at {now_pos}",
        offset + extent,
    );
    assert!(
        offset < now_pos - one_second,
        "and it must lie BEHIND the now-line, not start on it: starts at {offset}"
    );
    assert!(
        (hours(extent, axis) * 60.0 - 4.0).abs() < 0.05,
        "four minutes of it, spanned {:.2}m",
        hours(extent, axis) * 60.0
    );
}

/// The x of the first `<g class="day-data">` band — `data-lo` is the
/// leading edge of the data area, the same number `hours[0].x` reports.
fn first_band_x(svg: &str) -> f64 {
    let at = svg.find(r#"class="day-data""#).expect("a day band");
    let lo = svg[at..].find("data-lo=\"").expect("data-lo") + at + 9;
    let end = svg[lo..].find('"').unwrap() + lo;
    svg[lo..end].parse().expect("data-lo is a number")
}

/// `--label-width 0 --time-axis-height 0` — bands only, edge to edge, with
/// the gridlines still drawn (da-55ru). This is what the web asks for when
/// it draws its own date and axis labels.
#[test]
fn dayview_label_width_zero_drops_the_date_labels() {
    let db = fresh_db();
    entry_builder("workout")
        .verb(Verb::Switch)
        .time_start_utc(timestamp(noon_utc(0)))
        .insert(&db);

    let tmp = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();
    run_cli(
        &[
            "dayview",
            "-n",
            "3",
            "--label-width",
            "0",
            "--time-axis-height",
            "0",
            "--margin",
            "2",
            "-o",
            &path,
        ],
        &db,
    )
    .expect("dayview --label-width 0");

    let svg = std::fs::read_to_string(&path).unwrap();
    assert!(!svg.contains("date-label"), "no date labels: {svg}");
    assert!(!svg.contains("day-label"), "and no label column at all");
    assert!(!svg.contains("tick-label"), "no axis labels either");
    assert!(svg.contains(r#"class="gridline""#), "gridlines still drawn");
    assert_eq!(
        first_band_x(&svg),
        2.0,
        "the bands start at the margin, not after a label column"
    );
}

/// `--label-width 120` — the column is exactly 120 wide, the bands start
/// after it, and the date labels sit inside it.
#[test]
fn dayview_label_width_sets_the_date_column() {
    let db = fresh_db();
    entry_builder("workout")
        .verb(Verb::Switch)
        .time_start_utc(timestamp(noon_utc(0)))
        .insert(&db);

    let tmp = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();
    run_cli(
        &[
            "dayview",
            "--label-width",
            "120",
            "--margin",
            "2",
            "-o",
            &path,
        ],
        &db,
    )
    .expect("dayview --label-width 120");

    let svg = std::fs::read_to_string(&path).unwrap();
    assert_eq!(first_band_x(&svg), 122.0, "bands start at 120 + margin");
    // Right-aligned at the column's inner edge, so every label fits in 120.
    assert!(
        svg.contains(r#"<text class="date-label" x="116""#),
        "date labels sit inside the 120px column: {svg}"
    );
}

/// `--show json` carries the geometry a caller drawing its own labels
/// needs: the resolved `label_width`, the day pitch, and the SVG x of
/// every hour gridline — the same x the SVG draws them at.
#[test]
fn dayview_json_carries_the_label_geometry() {
    let db = fresh_db();
    entry_builder("workout")
        .verb(Verb::Switch)
        .time_start_utc(timestamp(noon_utc(0)))
        .insert(&db);

    let svg_file = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
    let json_file = tempfile::NamedTempFile::with_suffix(".json").unwrap();
    let argv = |out: &str| {
        vec![
            "dayview".to_string(),
            "-n".into(),
            "3".into(),
            "--label-width".into(),
            "0".into(),
            "--time-axis-height".into(),
            "0".into(),
            "-o".into(),
            out.to_string(),
        ]
    };
    let svg_argv = argv(svg_file.path().to_str().unwrap());
    run_cli(
        &svg_argv.iter().map(String::as_str).collect::<Vec<_>>(),
        &db,
    )
    .expect("dayview svg");
    let mut json_argv = argv(json_file.path().to_str().unwrap());
    json_argv.push("--show".into());
    json_argv.push("json".into());
    run_cli(
        &json_argv.iter().map(String::as_str).collect::<Vec<_>>(),
        &db,
    )
    .expect("dayview --show json");

    let svg = std::fs::read_to_string(svg_file.path()).unwrap();
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(json_file.path()).unwrap()).unwrap();

    assert_eq!(json["label_width"].as_f64(), Some(0.0));
    assert_eq!(json["day_height"].as_f64(), Some(100.0));
    assert_eq!(json["day_pitch"].as_f64(), Some(115.0), "band + gap");
    assert_eq!(json["margin"].as_f64(), Some(2.0));
    assert_eq!(json["time_axis_height"].as_f64(), Some(0.0));

    let hours = json["hours"].as_array().expect("hours array");
    assert_eq!(hours.len(), 25, "00..24 inclusive");
    assert_eq!(hours[0]["hour"].as_u64(), Some(0));
    let first_x = hours[0]["x"].as_f64().expect("hours[0].x");

    // The SVG is drawn inside `<g class="plot" transform="translate(m,m)">`,
    // so the gridline's own x1 plus the margin is what `hours[].x` reports.
    let at = svg.find(r#"<line class="gridline""#).expect("a gridline");
    let x1 = svg[at..].split("x1=\"").nth(1).unwrap();
    let x1: f64 = x1[..x1.find('"').unwrap()].parse().unwrap();
    assert_eq!(
        first_x,
        x1 + json["margin"].as_f64().unwrap(),
        "hours[0].x is the first gridline's x in the SVG"
    );

    // Every day carries its own date and the y its band is drawn at.
    let days = json["days"].as_array().expect("days");
    assert_eq!(days.len(), 3);
    for (i, day) in days.iter().enumerate() {
        assert!(day["date"].as_str().is_some(), "day {i} has an ISO date");
        assert_eq!(
            day["y"].as_f64(),
            Some(2.0 + i as f64 * 115.0),
            "day {i} sits a pitch below the one above it"
        );
    }
}

/// da-6gvw: `end work 5` stores a Block whose state is `false` — the
/// field was OFF for those five minutes. It must be a HOLE: nothing
/// painted, and the `work` block that encloses it cut in two.
///
/// The day is pinned: a day with two UTC offsets (as yesterday was on
/// 2026-10-26 in Europe/Berlin) draws blocks in lanes as `<path>`s (da-igzi6).
#[test]
fn a_false_dur_block_is_a_hole_cut_out_of_the_enclosing_block() {
    let db = fresh_db();
    let day = "2024-06-12";
    run_cli(&["start", "work", "-d", day, "-t", "0900"], &db).expect("start");
    run_cli(&["end", "work", "5", "-d", day, "-t", "1000"], &db).expect("end with dur");
    run_cli(&["end", "work", "-d", day, "-t", "1200"], &db).expect("end");

    let tmp = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();
    run_cli(
        &[
            "dayview",
            "--start-date",
            day,
            "--end-date",
            day,
            "--width",
            "2400",
            "--label-width",
            "0",
            "-o",
            &path,
        ],
        &db,
    )
    .expect("dayview dispatch");
    let svg = std::fs::read_to_string(&path).expect("read svg");

    let states: Vec<&str> = svg
        .match_indices(r#"<rect class="block""#)
        .map(|(i, _)| {
            let rect = &svg[i..i + svg[i..].find('>').unwrap()];
            let at = rect.find("data-state=\"").expect("data-state") + 12;
            &rect[at..at + rect[at..].find('"').unwrap()]
        })
        .collect();
    assert_eq!(
        states,
        vec!["on", "on"],
        "two halves of the `work` block and nothing else"
    );

    // Each half's span in minutes, from the first one's start.
    let instant = |rect: &str, key: &str| {
        let at = rect.find(&format!(r#"data-{key}=""#)).unwrap() + key.len() + 7;
        let iso = &rect[at..at + rect[at..].find('"').unwrap()];
        chrono::DateTime::parse_from_rfc3339(iso)
            .unwrap()
            .timestamp()
            / 60
    };
    let spans: Vec<(i64, i64)> = svg
        .match_indices(r#"<rect class="block""#)
        .map(|(i, _)| &svg[i..i + svg[i..].find('>').unwrap()])
        .map(|r| (instant(r, "from"), instant(r, "to")))
        .collect();
    let first = spans[0].0;
    assert_eq!(
        spans
            .iter()
            .map(|(a, b)| (a - first, b - first))
            .collect::<Vec<_>>(),
        [(0, 55), (60, 180)],
        "the hole runs [occur − dur, occur]: 09:00–09:55 and 10:00–12:00"
    );
    let titles: Vec<&str> = svg
        .match_indices("<title>")
        .map(|(i, _)| {
            let rest = &svg[i + 7..];
            &rest[..rest.find("</title>").unwrap()]
        })
        .collect();
    assert_eq!(
        titles,
        vec!["work: on", "work: on"],
        "both halves keep the region's label"
    );
}

/// Local 10:00, `days` days before yesterday, as UTC.
fn ten_am_days_before_yesterday(days: i64) -> chrono::DateTime<Utc> {
    let date = add_days(DatumTime::now().civil().date(), -1 - days);
    utc(Zone::host().resolve(date.at(10, 0, 0, 0)).for_boundary())
}

fn switch_at(db: &datum_core::db::Db, field: &str, state: serde_json::Value, days: i64) {
    entry_builder(field)
        .verb(Verb::Switch)
        .state(state)
        .time_start_utc(timestamp(ten_am_days_before_yesterday(days)))
        .insert(db);
}

/// The fields each day of `dayview --days <n>` ending yesterday draws.
fn fields_per_day(db: &datum_core::db::Db, n: u32) -> Vec<Vec<String>> {
    let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();
    let n = n.to_string();
    run_cli(
        &[
            "dayview",
            "--end-date",
            &yesterday(),
            "--days",
            &n,
            "--json",
            "-o",
            &path,
        ],
        db,
    )
    .expect("dayview --json dispatch");
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    json["days"]
        .as_array()
        .expect("days array")
        .iter()
        .map(|d| {
            d["fields"]
                .as_array()
                .expect("fields array")
                .iter()
                .map(|f| f["field"].as_str().unwrap().to_string())
                .collect()
        })
        .collect()
}

/// da-w17jo: a state switched on long before the day — past the fetch's
/// two-day buffer, with nothing logged since — is still in effect and
/// draws, as nowview draws it. One switched off since, or carried in as
/// null or IGNORED, does not.
#[test]
fn a_state_switched_on_before_the_fetch_buffer_is_carried_into_the_day() {
    let db = fresh_db();
    switch_at(&db, "mood5", serde_json::json!("happy"), 5);
    switch_at(&db, "mood30", serde_json::json!("calm"), 30);
    switch_at(&db, "gone", serde_json::json!("on"), 5);
    switch_at(&db, "gone", serde_json::json!(false), 4);
    switch_at(&db, "nothing", serde_json::Value::Null, 5);
    switch_at(&db, "ignored", serde_json::json!("IGNORED"), 5);

    assert_eq!(fields_per_day(&db, 1), [["mood30", "mood5"]]);
    // Every day of a multi-day view carries it, the first included.
    assert_eq!(fields_per_day(&db, 3), vec![vec!["mood30", "mood5"]; 3]);
}

/// A dot logged at `utc` by a clock in `zone`.
fn dot_in(db: &datum_core::db::Db, utc: &str, zone: &str) {
    let at = datum_core::time::DatumTime::from_utc_and_tz(utc.parse().unwrap(), zone).unwrap();
    entry_builder("water").time_start(at).insert(db);
}

/// `date` as `dayview` lays it out, in hours along its axis: each
/// stretch's wall clock and its seconds east of UTC, the dead zones, the
/// labels, the stretches that have a lane, and each dot's `(stretch, hour)`.
#[derive(Debug, PartialEq)]
struct Drawn {
    spans: Vec<(f64, f64)>,
    offsets: Vec<i64>,
    dead: Vec<(f64, f64)>,
    labels: Vec<String>,
    lanes: usize,
    dots: Vec<(u64, f64)>,
}

fn drawn(db: &datum_core::db::Db, date: &str) -> Drawn {
    let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();
    run_cli(&["dayview", "--json", "-d", date, "-o", &path], db).expect("dayview --json");
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let axis = json["time_axis_extent"].as_f64().unwrap();
    let hour = |px: &serde_json::Value| (px.as_f64().unwrap() / axis * 2400.0).round() / 100.0;
    let day = &json["days"][0];
    assert_eq!(day["date"], date);
    let list = |key: &str| day[key].as_array().cloned().unwrap_or_default();
    let from_to = |a: &serde_json::Value, b: &serde_json::Value| {
        (
            hour(a),
            hour(&(a.as_f64().unwrap() + b.as_f64().unwrap()).into()),
        )
    };
    Drawn {
        spans: (list("spans").iter())
            .map(|s| from_to(&s["time_offset"], &s["time_extent"]))
            .collect(),
        offsets: (list("spans").iter())
            .map(|s| s["offset_s"].as_i64().unwrap())
            .collect(),
        dead: (list("dead_zones").iter())
            .map(|z| from_to(&z[0], &z[1]))
            .collect(),
        labels: (list("zone_labels").iter())
            .map(|l| l["text"].as_str().unwrap().to_string())
            .collect(),
        lanes: (list("spans").iter())
            .filter(|s| s.get("lane").is_some())
            .count(),
        dots: (list("fields").iter())
            .flat_map(|f| f["points"].as_array().cloned().unwrap_or_default())
            .map(|p| (p["span"].as_u64().unwrap_or(0), hour(&p["time_pos"])))
            .collect(),
    }
}

/// da-1v9gp: a day is drawn on the clock it was lived by, whatever zone
/// the reader is in (the suite's host is not Berlin). The clock times a
/// forward jump skipped are a dead zone, and the ones a backward jump
/// repeated are a lane for each time they happened, with each entry in the
/// lane of the offset it was logged at.
#[test]
fn a_day_the_clock_jumped_in_is_drawn_on_the_clock_it_was_lived_by() {
    let _g = freeze_time("2026-11-01T12:00:00");
    let db = fresh_db();
    // 01:40 at +1, and 03:20 at +2 forty minutes later.
    dot_in(&db, "2026-03-29T00:40:00Z", "Europe/Berlin");
    dot_in(&db, "2026-03-29T01:20:00Z", "Europe/Berlin");
    // 02:20 at +2, and 02:15 at +1 fifty-five minutes later.
    dot_in(&db, "2026-10-25T00:20:00Z", "Europe/Berlin");
    dot_in(&db, "2026-10-25T01:15:00Z", "Europe/Berlin");

    let label = |a: &str, b: &str| vec![a.to_string(), b.to_string()];
    assert_eq!(
        drawn(&db, "2026-03-29"),
        Drawn {
            spans: vec![(0.0, 2.0), (3.0, 24.0)],
            offsets: vec![3600, 7200],
            dead: vec![(2.0, 3.0)],
            labels: label("UTC+1", "UTC+2"),
            lanes: 0,
            dots: vec![(0, 1.67), (1, 3.33)],
        }
    );
    assert_eq!(
        drawn(&db, "2026-10-25"),
        Drawn {
            spans: vec![(0.0, 3.0), (2.0, 24.0)],
            offsets: vec![7200, 3600],
            dead: vec![],
            labels: label("UTC+2", "UTC+1"),
            lanes: 2,
            dots: vec![(0, 2.33), (1, 2.25)],
        }
    );
    // An ordinary day between them is one stretch, midnight to midnight.
    assert_eq!(drawn(&db, "2026-06-01").spans, [(0.0, 24.0)]);
}

/// da-1v9gp: a traveller. Moscow (+3) until the first entry logged in
/// Berlin (+1), at 08:40 there, which is 10:40 in Moscow: the clock went
/// back two hours, and those two hours are a lane each.
#[test]
fn a_traveller_whose_clock_went_back_has_a_lane_for_each_zone() {
    let _g = freeze_time("2026-02-01T12:00:00");
    let db = fresh_db();
    dot_in(&db, "2026-01-10T09:00:00Z", "Europe/Moscow");
    dot_in(&db, "2026-01-11T03:30:00Z", "Europe/Moscow"); // 06:30
    dot_in(&db, "2026-01-11T06:20:00Z", "Europe/Moscow"); // 09:20
    dot_in(&db, "2026-01-11T07:40:00Z", "Europe/Berlin"); // 08:40
    dot_in(&db, "2026-01-11T08:10:00Z", "Europe/Berlin"); // 09:10

    assert_eq!(
        drawn(&db, "2026-01-11"),
        Drawn {
            spans: vec![(0.0, 10.67), (8.67, 24.0)],
            offsets: vec![10800, 3600],
            dead: vec![],
            labels: vec!["UTC+3".to_string(), "UTC+1".to_string()],
            lanes: 2,
            dots: vec![(0, 6.5), (0, 9.33), (1, 8.67), (1, 9.17)],
        }
    );
    // The day before was all Moscow's: 12:00 there, on a whole band, which
    // says whose clock it is though no end of it is labelled (da-3ctgr).
    let before = drawn(&db, "2026-01-10");
    assert_eq!(
        (before.spans, before.offsets, before.dots),
        (vec![(0.0, 24.0)], vec![10800], vec![(0, 12.0)])
    );
}

/// 2026-01-10's band as an SVG, its entries' ids dropped: a sample's
/// marks carry none, having no entry behind them.
fn day_svg(db: &datum_core::db::Db, extra: &[&str]) -> String {
    let tmp = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
    let path = tmp.path().to_str().unwrap();
    let argv = [
        "dayview",
        "--end-date",
        "2026-01-10",
        "--width",
        "600",
        "-o",
        path,
    ];
    run_cli(&[&argv[..], extra].concat(), db).expect("dayview");
    let svg = std::fs::read_to_string(path).unwrap();
    let mut parts = svg.split(r#" data-id=""#);
    let mut out = parts.next().unwrap().to_string();
    for p in parts {
        out += &p[p.find('"').unwrap() + 1..];
    }
    out
}

/// da-srrqd: `--sample SPEC` draws a field with nothing on the day as the
/// same entries logged for real would be drawn, byte for byte, in the
/// spec it is given and not the one stored, and writes nothing.
#[test]
fn a_sample_is_drawn_as_its_entries_would_be() {
    let at = |t: &str| format!("2026-01-10 {t}");
    let shapes: [(&str, &str, Vec<Vec<String>>); 5] = [
        (
            "pill",
            r##"{"field":"pill","verb":"occur","color":"#00aa00","symbol":"★","symbol_scale":1.5,"allowed_states":null,"state_colors":{}}"##,
            [
                "01:30", "04:30", "06:00", "10:30", "14:30", "16:30", "20:30", "22:30",
            ]
            .map(|t| vec!["occur".into(), "pill".into(), "-t".into(), at(t)])
            .into(),
        ),
        (
            "lamp",
            r#"{"field":"lamp","verb":"start","allowed_states":null,"state_colors":{}}"#,
            [
                "01:00", "04:00", "06:30", "11:00", "14:00", "17:30", "20:30", "23:00",
            ]
            .iter()
            .enumerate()
            .map(|(i, t)| {
                vec![
                    ["start", "end"][i % 2].into(),
                    "lamp".into(),
                    "-t".into(),
                    at(t),
                ]
            })
            .collect(),
        ),
        (
            "mood",
            r##"{"field":"mood","verb":"switch","allowed_states":["happy","sad"],"state_colors":{"happy":"#ff0000"}}"##,
            [
                "01:00", "04:00", "06:30", "11:00", "14:00", "17:30", "20:30", "23:00",
            ]
            .iter()
            .enumerate()
            .map(|(i, t)| match ["happy", "sad", "end"][i % 3] {
                "end" => vec!["end".into(), "mood".into(), "-t".into(), at(t)],
                s => vec!["switch".into(), "mood".into(), s.into(), "-t".into(), at(t)],
            })
            .collect(),
        ),
        // A switch with no states named and never off: a bare `switch` stores
        // `true`, and holds it the rest of the day.
        (
            "env",
            r#"{"field":"env","verb":"switch","allowed_states":null,"state_colors":{},"never_false":true}"#,
            vec![vec![
                "switch".into(),
                "env".into(),
                "-t".into(),
                at("01:00"),
            ]],
        ),
        // An all-day field: its one entry for the day, in the all-day band (da-0cf4z).
        (
            "steps",
            r#"{"field":"steps","verb":"allday","allowed_states":null,"state_colors":{}}"#,
            vec![vec![
                "allday".into(),
                "steps".into(),
                "-d".into(),
                "2026-01-10".into(),
            ]],
        ),
    ];
    for (field, spec, lines) in shapes {
        let sampled = fresh_db();
        let svg = day_svg(&sampled, &["--sample", spec]);
        assert!(
            svg.contains(&format!(r#"data-field="{field}""#)),
            "{field}: {svg}"
        );
        assert!(
            sampled.distinct_fields().unwrap().is_empty(),
            "{field}: an entry written"
        );
        assert!(
            sampled.load_spec(field).unwrap().is_none(),
            "{field}: its spec written"
        );

        let logged = fresh_db();
        run_cli(&["setup", field, "--from-json", spec], &logged).unwrap();
        for line in &lines {
            let line: Vec<&str> = line.iter().map(String::as_str).collect();
            run_cli(&line, &logged).unwrap();
        }
        // All but when each was logged (da-k16pi): no entry is behind a sample.
        let mut logged = day_svg(&logged, &[]);
        while let Some(at) = logged.find(r#" data-created=""#) {
            let end = at + 15 + logged[at + 15..].find('"').unwrap() + 1;
            logged.replace_range(at..end, "");
        }
        assert_eq!(svg, logged, "{field}");
    }
}

/// da-srrqd: where the field has entries on the day the band draws those,
/// in the spec it is given, and no sample.
#[test]
fn a_field_with_entries_on_the_day_draws_them_and_no_sample() {
    let db = fresh_db();
    run_cli(&["occur", "pill", "-t", "2026-01-10 12:00"], &db).unwrap();
    let spec = r##"{"field":"pill","verb":"occur","color":"#00aa00","allowed_states":null,"state_colors":{}}"##;
    let svg = day_svg(&db, &["--sample", spec]);
    assert_eq!(svg.matches("point-fg").count(), 1, "{svg}");
    assert!(svg.contains("#00aa00"), "{svg}");
    assert!(!day_svg(&db, &[]).contains("#00aa00"));
}

/// da-8l6ol: a sample given its `day` draws it, at its times and with its
/// values, as the same entries logged would be drawn; a span whose `to` is
/// before its `from` runs past midnight, so the day holds both its ends.
#[test]
fn a_samples_given_day_is_drawn_at_its_times_with_its_values() {
    let at = |d: u32, t: &str| format!("2026-01-{d} {t}");
    let line = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    let shapes: [(&str, &str, Vec<Vec<String>>); 4] = [
        (
            "pill",
            r##"{"field":"pill","verb":"occur","allowed_states":null,"state_colors":{},"day":[{"at":"07:12","dose":2},{"at":"19:40"}]}"##,
            vec![
                line(&["occur", "pill", "dose=2", "-t", &at(10, "07:12")]),
                line(&["occur", "pill", "-t", &at(10, "19:40")]),
            ],
        ),
        (
            "lamp",
            r#"{"field":"lamp","verb":"start","allowed_states":null,"state_colors":{},"day":[{"from":"12:00","to":"13:15"},{"from":"22:30","to":"06:45"}]}"#,
            vec![
                line(&["start", "lamp", "-t", &at(10, "12:00")]),
                line(&["end", "lamp", "-t", &at(10, "13:15")]),
                line(&["start", "lamp", "-t", &at(9, "22:30")]),
                line(&["end", "lamp", "-t", &at(10, "06:45")]),
                line(&["start", "lamp", "-t", &at(10, "22:30")]),
                line(&["end", "lamp", "-t", &at(11, "06:45")]),
            ],
        ),
        (
            "mood",
            r##"{"field":"mood","verb":"switch","allowed_states":["happy","sad"],"state_colors":{"happy":"#ff0000"},"day":[{"at":"08:00","state":"happy"},{"at":"15:20","state":"sad"}]}"##,
            vec![
                line(&["switch", "mood", "happy", "-t", &at(10, "08:00")]),
                line(&["switch", "mood", "sad", "-t", &at(10, "15:20")]),
            ],
        ),
        (
            "steps",
            r#"{"field":"steps","verb":"allday","allowed_states":null,"state_colors":{},"day":8000}"#,
            vec![line(&["allday", "steps", "8000", "-d", "2026-01-10"])],
        ),
    ];
    for (field, spec, lines) in shapes {
        let sampled = fresh_db();
        let svg = day_svg(&sampled, &["--sample", spec]);
        assert!(
            sampled.distinct_fields().unwrap().is_empty(),
            "{field}: an entry written"
        );

        let logged = fresh_db();
        run_cli(&["setup", field, "--from-json", spec], &logged).unwrap();
        for line in &lines {
            let line: Vec<&str> = line.iter().map(String::as_str).collect();
            run_cli(&line, &logged).unwrap();
        }
        let mut logged = day_svg(&logged, &[]);
        while let Some(at) = logged.find(r#" data-created=""#) {
            let end = at + 15 + logged[at + 15..].find('"').unwrap() + 1;
            logged.replace_range(at..end, "");
        }
        assert_eq!(svg, logged, "{field}");
        if field == "lamp" {
            // Noon's block, and the night's two ends.
            assert_eq!(svg.matches("<rect class=\"block").count(), 3, "{svg}");
        }
    }
}

/// da-8l6ol: a given day's values reach the marks, so a value-keyed
/// `symbol_by` draws each moment's own symbol, which the fixed spots, with
/// no data, never do.
#[test]
fn a_samples_given_day_picks_its_symbol_by_value() {
    let spec = |day: &str| {
        format!(
            r#"{{"field":"mood","verb":"occur","symbol":"😐","symbol_by":{{"key":"level","map":{{"-5":"😭","5":"🤩"}}}}{day}}}"#
        )
    };
    let given = day_svg(
        &fresh_db(),
        &[
            "--sample",
            &spec(r#","day":[{"at":"09:00","level":5},{"at":"21:00","level":-5}]"#),
        ],
    );
    assert!(given.contains("🤩") && given.contains("😭"), "{given}");
    assert!(
        given.find("🤩") < given.find("😭"),
        "in the day's order: {given}"
    );
    let fixed = day_svg(&fresh_db(), &["--sample", &spec("")]);
    assert!(!fixed.contains("🤩") && !fixed.contains("😭"), "{fixed}");
    assert!(fixed.contains("😐"), "{fixed}");
}

/// da-8l6ol: a day that does not fit its field's kind is refused, naming
/// the shape it takes, as is a day under `--context`, which has no clock.
#[test]
fn a_samples_day_must_fit_its_kind() {
    let db = fresh_db();
    let dayview = |spec: &str, extra: &[&str]| {
        let out = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
        let argv = [
            "dayview",
            "-o",
            out.path().to_str().unwrap(),
            "--sample",
            spec,
        ];
        run_cli(&[&argv[..], extra].concat(), &db)
            .unwrap_err()
            .to_string()
    };
    for (spec, shape) in [
        (
            r#"{"field":"pill","verb":"occur","day":[{"from":"07:00","to":"08:00"}]}"#,
            "{at, <key>: value}",
        ),
        (
            r#"{"field":"lamp","verb":"start","day":[{"at":"07:00"}]}"#,
            "{from, to}",
        ),
        // A moment and an on/off carry no state, as on a log line.
        (
            r#"{"field":"pill","verb":"occur","day":[{"at":"07:00","state":"x"}]}"#,
            "{at, <key>: value}",
        ),
        (
            r#"{"field":"lamp","verb":"start","day":[{"from":"07:00","state":"x"}]}"#,
            "{from, to}",
        ),
        (
            r#"{"field":"mood","verb":"switch","day":[{"at":"25:00","state":"x"}]}"#,
            "{at, state}",
        ),
        (
            r#"{"field":"steps","verb":"allday","day":[{"at":"07:00"}]}"#,
            "a value",
        ),
    ] {
        let err = dayview(spec, &["--end-date", "2026-01-10"]);
        assert!(err.contains(shape), "{spec}: {err}");
    }
    let err = dayview(
        r#"{"field":"pill","verb":"occur","day":[{"at":"07:00"}]}"#,
        &["--context", "none"],
    );
    assert!(err.contains("--context"), "{err}");
    assert!(db.distinct_fields().unwrap().is_empty());
}

/// da-efxk5: `--digests` gives each named day's picture
/// as SHA-256 of the SVG its own `--days 1 --end-date` run draws, so a
/// write into one day changes its digest and no other's.
#[test]
fn digests_are_each_days_own_picture() {
    use sha2::{Digest, Sha256};
    let db = fresh_db();
    for back in [1, 2] {
        entry_builder("coffee")
            .verb(Verb::Point)
            .state(serde_json::json!(1))
            .time_start_utc(timestamp(noon_utc(back)))
            .insert(&db);
    }
    let band = [
        "--width",
        "300",
        "--day-height",
        "40",
        "--margin",
        "0",
        "--label-width",
        "0",
    ];
    let out = |argv: &[&str]| {
        let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        let path = tmp.path().to_str().unwrap();
        run_cli(&[&["dayview", "-o", path][..], &band, argv].concat(), &db).expect("dayview");
        std::fs::read_to_string(path).unwrap()
    };
    let digests = || {
        let json: serde_json::Value =
            serde_json::from_str(&out(&["--show", "json", "--digests", "1,2"])).unwrap();
        ["1", "2"].map(|k| json["digests"][k].as_str().unwrap().to_string())
    };
    let picture = |back: &str| format!("{:x}", Sha256::digest(out(&["--end-date", back])));

    let before = digests();
    assert_eq!(before, [picture("-1"), picture("-2")]);
    // Another field: a coffee's block on day 2 runs to day 1's, and its
    // title names where it ends, so a coffee on day 1 redraws day 2 too.
    entry_builder("walk")
        .verb(Verb::Point)
        .time_start_utc(timestamp(noon_utc(1) + chrono::Duration::hours(2)))
        .insert(&db);
    let after = digests();
    assert_ne!(after[0], before[0], "the day written into kept its digest");
    assert_eq!(
        after[1], before[1],
        "a day nothing touched changed its digest"
    );
    assert_eq!(after[0], picture("-1"));
}

/// da-p5lyt: `--pictures` gives each named day's SVG as
/// its own `--days 1 --end-date` run draws it, so one run answers the
/// bands a strip lacks.
#[test]
fn pictures_are_each_days_own_picture() {
    let db = fresh_db();
    // The second coffee on day 20 repeats the first: a finding there.
    for at in [1, 3, 20]
        .map(noon_utc)
        .into_iter()
        .chain([noon_utc(20) + chrono::Duration::hours(1)])
    {
        entry_builder("coffee")
            .verb(Verb::Point)
            .state(serde_json::json!(1))
            .time_start_utc(timestamp(at))
            .insert(&db);
    }
    let band = ["--width", "300", "--day-height", "40", "--margin", "0"];
    let out = |argv: &[&str]| {
        let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        let path = tmp.path().to_str().unwrap();
        run_cli(&[&["dayview", "-o", path][..], &band, argv].concat(), &db).expect("dayview");
        std::fs::read_to_string(path).unwrap()
    };
    let json: serde_json::Value =
        serde_json::from_str(&out(&["--show", "json", "--pictures", "3,20,1,2"])).unwrap();
    // A day far from the others reads what `check integrity` finds apart.
    for back in ["1", "2", "3", "20"] {
        let own = out(&["--end-date", &format!("-{back}")]);
        assert!(
            back != "20" || own.contains("integrity-error"),
            "day 20: no finding"
        );
        assert_eq!(
            json["pictures"][back].as_str(),
            Some(own.as_str()),
            "day {back}"
        );
    }
    // The days asked and nothing else: the strip's geometry is a run of its
    // own, so a layout here was a day drawn for no reader (da-7z5i9).
    let keys: Vec<&String> = json.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["pictures"], "{json}");
}

/// The band ending now around a `--sample` of `spec` (none for `""`), drawn `--context ctx`.
fn around(db: &datum_core::db::Db, spec: &str, ctx: &str) -> String {
    let tmp = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
    let path = tmp.path().to_str().unwrap();
    let argv = [
        "dayview",
        "--width",
        "600",
        "--label-width",
        "0",
        "-o",
        path,
    ];
    let sample: &[&str] = if spec.is_empty() {
        &[]
    } else {
        &["--sample", spec]
    };
    run_cli(&[&argv[..], sample, &["--context", ctx]].concat(), db).expect("dayview");
    std::fs::read_to_string(path).unwrap()
}

/// The fields a band draws, by their groups.
fn fields_drawn(svg: &str) -> Vec<&str> {
    let mut out: Vec<&str> = (svg.split(r#"<g class="field" data-field=""#).skip(1))
        .map(|p| &p[..p.find('"').unwrap()])
        .collect();
    out.sort();
    out
}

const PILL: &str = r#"{"field":"pill","verb":"occur","allowed_states":null,"state_colors":{}}"#;

/// The other fields of [`around`]'s tests: one in a state since five hours
/// ago, one dotted an hour ago, and a close with no open half an hour ago,
/// which `check integrity` flags.
fn neighbours() -> datum_core::db::Db {
    let db = fresh_db();
    for line in [
        &["switch", "mood", "happy", "-t", "-300"][..],
        &["occur", "coffee", "-t", "-60"],
        &["end", "lamp", "-t", "-30"],
    ] {
        run_cli(line, &db).unwrap();
    }
    db
}

/// da-jc8ic: `--context none` is the sample's field alone, and its sample
/// even where it has entries on the day.
#[test]
fn context_none_draws_the_sample_alone() {
    let db = neighbours();
    run_cli(&["occur", "pill", "-t", "-90"], &db).unwrap();
    let svg = around(&db, PILL, "none");
    assert_eq!(fields_drawn(&svg), ["pill"], "{svg}");
    assert_eq!(svg.matches("point-fg").count(), 8, "{svg}");
    assert!(!svg.contains("integrity-error"), "{svg}");
}

/// da-jc8ic: `--context now` draws each other field's state now across the
/// whole band, not a dot of the last minute, and the sample over it.
#[test]
fn context_now_draws_every_state_across_the_band() {
    let db = neighbours();
    run_cli(&["occur", "coffee"], &db).unwrap();
    run_cli(&["occur", "pill", "-t", "-90"], &db).unwrap();
    let svg = around(&db, PILL, "now");
    assert_eq!(fields_drawn(&svg), ["mood", "pill"], "{svg}");
    let mood = svg
        .split("<rect")
        .find(|r| r.contains(r#"class="block""#) && r.contains(r#"data-field="mood""#))
        .unwrap_or_else(|| panic!("{svg}"));
    let attr = |name: &str| -> f64 {
        let at = mood.find(&format!(r#" {name}=""#)).unwrap() + name.len() + 3;
        mood[at..at + mood[at..].find('"').unwrap()]
            .parse()
            .unwrap()
    };
    assert_eq!((attr("x"), attr("width")), (0.0, 596.0), "{mood}");
    assert_eq!(svg.matches("point-fg").count(), 8, "the sample: {svg}");
}

/// da-jc8ic: `--context 12h` is the twelve hours before now with no
/// integrity marks, the field's own entries in them drawn and no sample;
/// a field with none there is sampled.
#[test]
fn context_window_draws_its_data_and_the_field_s_own_entries() {
    // Midday: in the first hours of a day the neighbours fall on yesterday,
    // which the plain `dayview` below does not draw (da-ah8h5).
    let _g = freeze_time("2026-10-27T12:00:00");
    let db = neighbours();
    let tmp = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
    let path = tmp.path().to_str().unwrap();
    run_cli(&["dayview", "-o", path], &db).unwrap();
    let today = std::fs::read_to_string(path).unwrap();
    assert!(
        today.contains("integrity-error"),
        "the close with no open: {today}"
    );
    let sampled = around(&db, PILL, "12h");
    assert_eq!(
        fields_drawn(&sampled),
        ["coffee", "mood", "pill"],
        "{sampled}"
    );
    assert!(!sampled.contains("integrity-error"), "{sampled}");
    assert_eq!(sampled.matches("point-fg").count(), 1 + 8, "{sampled}");
    let own = |svg: &str| -> usize {
        let at = svg.find(r#"<g class="field" data-field="pill">"#).unwrap();
        let group = &svg[at..at + svg[at..].find("</g>").unwrap()];
        group.matches("data-id=").count()
    };
    assert_eq!(own(&sampled), 0, "a sample has no entry behind it");

    run_cli(&["occur", "pill", "-t", "-90"], &db).unwrap();
    let placed = around(&db, PILL, "12h");
    assert_eq!(placed.matches("point-fg").count(), 1 + 1, "{placed}");
    assert_eq!(own(&placed), 1, "the entry's own: {placed}");
}

/// da-y72v8: every context is a band ending now, its now-line at the right
/// edge (600 wide, a margin of 2 each side: 596 of data), the sample there or not.
#[test]
fn every_context_ends_at_now() {
    let db = neighbours();
    for ctx in ["none", "now", "6h"] {
        for spec in [PILL, ""] {
            let svg = around(&db, spec, ctx);
            let line = svg
                .split("<line")
                .find(|l| l.contains(r#"class="current-time-line""#))
                .unwrap_or_else(|| panic!("{ctx} {spec}: no now-line: {svg}"));
            assert!(line.contains(r#" x1="596""#), "{ctx} {spec}: {line}");
        }
    }
}

/// da-y72v8: with no `--sample`, the context alone: `none` draws nothing,
/// `now` the states now, a duration every field's entries in it.
#[test]
fn a_context_with_no_sample_draws_no_sample() {
    let db = neighbours();
    assert!(fields_drawn(&around(&db, "", "none")).is_empty());
    assert_eq!(fields_drawn(&around(&db, "", "now")), ["mood"]);
    let window = around(&db, "", "6h");
    assert_eq!(fields_drawn(&window), ["coffee", "mood"], "{window}");
    assert_eq!(
        window.matches("point-fg").count(),
        1,
        "coffee's own: {window}"
    );
}

/// A window is one band before now: a flag naming days, or the vertical
/// band its ticks are not measured for, is refused, not dropped unsaid.
#[test]
fn a_window_context_refuses_what_it_would_drop() {
    let db = fresh_db();
    for extra in [
        &["--days", "3"][..],
        &["--end-date", "-1"],
        &["--start-date", "-2"],
        &["--digests", "1"],
        &["--pictures", "1"],
        &["--orientation", "vertical"],
    ] {
        for ctx in ["none", "now", "12h"] {
            let argv = [&["dayview", "--sample", PILL, "--context", ctx][..], extra].concat();
            let err = run_cli(&argv, &db).unwrap_err().to_string();
            assert!(err.starts_with("--context"), "{argv:?}: {err}");
        }
    }
    let tmp = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
    let path = tmp.path().to_str().unwrap();
    let ok = [
        "dayview",
        "--days",
        "1",
        "--sample",
        PILL,
        "--context",
        "12h",
        "-o",
        path,
    ];
    run_cli(&ok, &db).expect("--days 1 is the one band");
}

/// `--data-layer` (da-0e06p): the bands alone, for datum.day's nowview to
/// crop under an overlay of its own — no gridlines, no now-line, and the
/// state still running drawn on to the day's end, where the plain picture
/// stops it at now.
#[test]
fn dayview_data_layer_is_the_bands_alone() {
    let db = fresh_db();
    entry_builder("mood")
        .verb(Verb::Switch)
        .state(serde_json::json!("calm"))
        .time_start_utc(timestamp(utc_now() - chrono::Duration::minutes(10)))
        .insert(&db);
    let picture = |extra: &[&str]| {
        let tmp = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
        let path = tmp.path().to_str().unwrap().to_string();
        let mut argv = vec!["dayview", "-o", &path, "--width", "1440", "--days", "1"];
        argv.extend_from_slice(extra);
        run_cli(&argv, &db).expect("dayview dispatch");
        std::fs::read_to_string(&path).expect("read svg")
    };
    let attr = |svg: &str, tag: &str, name: &str| {
        let at = svg.find(tag).unwrap_or_else(|| panic!("no {tag} in {svg}"));
        let rest = &svg[at..];
        let from = rest.find(&format!(r#" {name}=""#)).unwrap() + name.len() + 3;
        rest[from..from + rest[from..].find('"').unwrap()].to_string()
    };

    let whole = picture(&[]);
    assert!(whole.contains(r#"class="gridline""#) && whole.contains("current-time-line"));
    assert_ne!(
        attr(&whole, r#"data-state="calm""#, "data-to"),
        attr(&whole, r#"class="day-data""#, "data-to"),
        "the plain picture stops a running state at now"
    );

    let layer = picture(&["--data-layer"]);
    assert!(!layer.contains("gridline"), "{layer}");
    assert!(!layer.contains("current-time-line"), "{layer}");
    assert_eq!(
        attr(&layer, r#"data-state="calm""#, "data-to"),
        attr(&layer, r#"class="day-data""#, "data-to"),
        "a data layer draws a running state on to the day's end"
    );
    // And says when it was drawn, today alone (da-8xy6u).
    let drawn =
        chrono::DateTime::parse_from_rfc3339(&attr(&layer, r#"class="day-data""#, "data-drawn"))
            .unwrap();
    assert!(
        (utc_now() - drawn.with_timezone(&Utc)).num_seconds().abs() < 60,
        "{drawn}"
    );
    // The word, not a date from the host's clock: the day is cut in the zone
    // the entry holds, UTC here, and the host's yesterday can be its today.
    assert!(!picture(&["--data-layer", "--end-date", "yesterday"]).contains("data-drawn"));
}

/// da-m6i2a: a data layer is its day by instant, at a second a unit,
/// whatever `--width`: so a view scales one picture of it to any box. A
/// day the clock went back in is one stretch 25 hours long, a dot an hour
/// after the other drawn 3600 units on from it, and no clock is named,
/// which tells datum.day to draw that day's row as the CLI's own picture.
/// A day one clock read names it, as the lived picture does.
#[test]
fn a_data_layer_is_its_day_by_instant_at_a_second_a_unit() {
    let db = fresh_db();
    dot_in(&db, "2026-10-25T00:20:00Z", "Europe/Berlin");
    dot_in(&db, "2026-10-25T01:20:00Z", "Europe/Berlin");
    dot_in(&db, "2026-10-27T09:00:00Z", "Europe/Berlin");
    let layer = |date: &str| {
        let tmp = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
        let path = tmp.path().to_str().unwrap().to_string();
        let argv = [
            "dayview",
            "--data-layer",
            "--width",
            "700",
            "--end-date",
            date,
            "-o",
            &path,
        ];
        run_cli(&argv, &db).expect("dayview dispatch");
        let svg = std::fs::read_to_string(&path).expect("read svg");
        // Each `tag`'s attribute `name`, where it has one.
        let attrs = |tag: &str, name: &str| -> Vec<Option<String>> {
            (svg.match_indices(tag))
                .map(|(i, _)| {
                    let el = &svg[i..i + svg[i..].find('>').unwrap()];
                    let at = el.find(&format!(r#" {name}=""#))? + name.len() + 3;
                    Some(el[at..at + el[at..].find('"').unwrap()].to_string())
                })
                .collect()
        };
        let span = r#"class="day-data""#;
        let spans: Vec<_> = (attrs(span, "data-hi").into_iter().flatten())
            .zip(attrs(span, "data-offset"))
            .collect();
        let dots: Vec<f64> = (attrs(r#"<circle class="point-bg""#, "cx").into_iter())
            .map(|cx| cx.unwrap().parse().unwrap())
            .collect();
        (spans, dots)
    };

    let (spans, dots) = layer("2026-10-25");
    assert_eq!(
        spans,
        vec![("90000".to_string(), None)],
        "one stretch, 25 hours, no one clock"
    );
    assert_eq!(dots.len(), 2);
    assert!((dots[1] - dots[0] - 3600.0).abs() < 1e-6, "{dots:?}");

    let (spans, _) = layer("2026-10-27");
    assert_eq!(spans, vec![("86400".to_string(), Some("3600".to_string()))]);
}

/// The page's check of the days on screen (`layersArgv`): `--digests` of a
/// data layer, the day `days_back` ago alone, and that day drawn afresh.
fn kept_and_drawn(db: &datum_core::db::Db, days_back: i64) -> (String, String) {
    use sha2::{Digest, Sha256};
    let date = utc_date(days_back).to_string();
    let json = |kind: &str| -> serde_json::Value {
        let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        let path = tmp.path().to_str().unwrap();
        let argv = [
            "dayview",
            "--data-layer",
            "--day-height",
            "100",
            "--end-date",
            &date,
        ];
        run_cli(
            &[&argv[..], &["-o", path, "--show", "json", kind, "0"]].concat(),
            db,
        )
        .expect("dayview");
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    let digest = json("--digests")["digests"]["0"]
        .as_str()
        .unwrap()
        .to_string();
    let picture = json("--pictures")["pictures"]["0"]
        .as_str()
        .unwrap()
        .to_string();
    (digest, format!("{:x}", Sha256::digest(picture)))
}

/// Run each `;`-separated line of `script` on `db`. A word `@N/hh:mm` is that
/// time UTC on the day N back; a log names no zone but UTC's unless it says.
fn script(db: &datum_core::db::Db, script: &str) {
    for line in script.split(';') {
        let mut argv: Vec<String> = (line.split_whitespace())
            .map(
                |w| match w.strip_prefix('@').and_then(|w| w.split_once('/')) {
                    Some((back, hm)) => {
                        let date = utc_date(back.parse().unwrap());
                        format!("{date}T{hm}:00+00:00")
                    }
                    None => w.to_string(),
                },
            )
            .collect();
        let logs = ["moment", "switch", "start", "stop"].contains(&argv[0].as_str());
        if logs && !argv.iter().any(|w| w == "-z") {
            argv.extend(["-z".into(), "UTC".into()]);
        }
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        run_cli(&argv, db).unwrap_or_else(|e| panic!("{argv:?}: {e}"));
    }
}

/// da-7z5i9: a day's digest kept by one check is the digest a fresh drawing
/// gives after every kind of write that changes the day's picture from
/// outside it: a block past its midnight ended, a row before the one ending
/// it, the state carried in taken back, a zone change after it, a spec, a
/// block reaching back into it, its own row retimed out of it. Each field
/// is logged before its case, so that only the spec's case writes a spec.
#[test]
fn a_kept_digest_is_what_drawing_the_day_gives_after_any_write() {
    let mut stale = Vec::new();
    for (setup, write) in [
        (
            "switch mood happy -t @2/20:00",
            "switch mood sad -t @1/00:30",
        ),
        ("start work -t @2/20:00", "stop work -t @1/00:30"),
        (
            "switch mood happy -t @2/20:00; switch mood sad -t @1/09:00",
            "switch mood calm -t @1/01:00",
        ),
        (
            "switch mood calm -t @30/12:00; switch mood happy -t @9/12:00",
            "undo",
        ),
        (
            "moment coffee -t @2/12:00",
            "moment coffee -t @1/02:00 -z America/Los_Angeles",
        ),
        ("moment coffee -t @2/12:00", "setup coffee --color #ff0000"),
        (
            "moment read dur=1h -t @20/12:00; moment coffee -t @2/12:00",
            "moment read dur=2h -t @1/00:30",
        ),
        ("moment coffee -t @2/12:00", "retime coffee -t @1/12:00"),
    ] {
        let db = fresh_db();
        script(&db, setup);
        let (kept, before) = kept_and_drawn(&db, 2);
        assert_eq!(kept, before, "{setup}");
        script(&db, write);
        let (kept, after) = kept_and_drawn(&db, 2);
        assert_ne!(after, before, "{setup}; {write}: the day did not change");
        if kept != after {
            stale.push(format!("{setup}; {write}"));
        }
    }
    assert!(stale.is_empty(), "kept a picture these changed: {stale:#?}");
}

/// da-7z5i9: a check after a write that cannot change the day answers from
/// what the last one kept, and draws nothing: a digest planted in its place
/// comes back. A write that can, the first of a field whose block runs past
/// the day's midnight, is drawn and kept again; one after the row ending that
/// block is not.
#[test]
fn a_check_answers_a_day_no_write_reached_from_what_it_kept() {
    let db = fresh_db();
    script(
        &db,
        "start walk -t @2/12:00; stop walk -t @2/13:00; switch mood happy -t @2/20:00",
    );
    let plant = || {
        db.conn()
            .execute("UPDATE dayview_kept SET digest = 'planted'", [])
            .unwrap();
    };
    let (kept, drawn) = kept_and_drawn(&db, 2);
    assert_eq!(kept, drawn);
    plant();
    script(&db, "start walk -t @1/09:00");
    assert_eq!(kept_and_drawn(&db, 2).0, "planted", "walk ended on the day");
    script(&db, "switch mood calm -t @1/09:00");
    let (kept, drawn) = kept_and_drawn(&db, 2);
    assert_eq!(kept, drawn, "mood's block ends at this row");
    plant();
    script(&db, "switch mood sad -t @1/15:00");
    assert_eq!(
        kept_and_drawn(&db, 2).0,
        "planted",
        "after the row ending it"
    );
}

/// `datum dayview --show json` of `db`, as JSON.
fn dayview_json(db: &datum_core::db::Db, extra: &[&str]) -> serde_json::Value {
    let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();
    let argv: Vec<&str> = ["dayview", "--show", "json", "-o", &path]
        .into_iter()
        .chain(extra.iter().copied())
        .collect();
    run_cli(&argv, db).expect("dayview --show json");
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

/// da-bz9pb, vividn, 2026-11-05: «a special band between the date label and
/// the start of the day strip that shows the field's symbol at its y
/// position … If there is no ALLDAY data visible, then this strip
/// disappears». A full-day entry of any kind is a mark in that band at its
/// field's height, and none on the time axis.
#[test]
fn allday_entries_are_their_fields_symbols_in_a_band_before_the_time_axis() {
    let db = fresh_db();
    // Now, so it is today's whatever the hour.
    run_cli(&["moment", "tea"], &db).unwrap();
    let plain = dayview_json(&db, &[]);
    assert!(
        plain.get("allday_width").is_none(),
        "no ALLDAY entry, no band"
    );
    let start = plain["margin"].as_f64().unwrap() + plain["label_width"].as_f64().unwrap();
    assert_eq!(
        plain["hours"][0]["x"].as_f64(),
        Some(start),
        "the time axis starts at the label"
    );

    run_cli(&["moment", "coffee", "-D"], &db).unwrap();
    run_cli(&["change", "mood", "happy", "-D"], &db).unwrap();
    let layout = dayview_json(&db, &[]);
    let band = layout["allday_width"].as_f64().expect("a band");
    assert!(band > 0.0);
    assert_eq!(
        layout["hours"][0]["x"].as_f64(),
        Some(start + band),
        "the time axis starts after it"
    );

    let fields = layout["days"][0]["fields"].as_array().unwrap();
    let marks = |name: &str| -> Vec<serde_json::Value> {
        let field = fields.iter().find(|f| f["field"] == name).expect(name);
        let lane =
            field["cross_offset"].as_f64().unwrap() + field["cross_extent"].as_f64().unwrap() / 2.0;
        let points = field["points"].as_array().unwrap().clone();
        for p in points.iter().filter(|p| p["allday"] == true) {
            assert_eq!(
                p["cross_pos"].as_f64(),
                Some(lane),
                "{name}'s mark is at its field's height"
            );
            let (at, r) = (p["time_pos"].as_f64().unwrap(), p["r"].as_f64().unwrap());
            assert!(
                at + r <= 0.0 && at - r >= -band,
                "{name}'s mark is inside the band: {at}"
            );
        }
        points
    };
    // A moment's dot moves into the band; a change keeps its block and has
    // its mark there too.
    assert!(marks("coffee").iter().all(|p| p["allday"] == true));
    assert_eq!(
        marks("mood").iter().filter(|p| p["allday"] == true).count(),
        1
    );
    assert!(marks("tea").iter().all(|p| p.get("allday").is_none()));

    // The data layer, which the day strip draws its own labels beside, has
    // no band: the marks stand before its picture, in `g.allday`, to lift.
    let tmp = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
    let path = tmp.path().to_str().unwrap().to_string();
    run_cli(&["dayview", "--data-layer", "-o", &path], &db).unwrap();
    let svg = std::fs::read_to_string(&path).unwrap();
    let allday = &svg[svg.find(r#"<g class="allday""#).expect("an ALLDAY group")..];
    assert!(allday.contains(r#"data-field="coffee""#) && allday.contains(r#"data-field="mood""#));
    let on_axis = &svg[..svg.find(r#"<g class="allday""#).unwrap()];
    assert!(
        !on_axis.contains(r#"<circle class="point-bg" cx="0""#),
        "no dot at midnight: {on_axis}"
    );
}
