//! The dayview marks what `datum check integrity` finds (da-0lful): on
//! the day the flagged entry happened, not the day the warning was filed,
//! repeated states included, a resolved warning not.
#![allow(clippy::disallowed_types)] // native tests: `chrono::Local` is the host zone the binary reads too

use std::path::Path;
use std::process::Command;

use chrono::{Local, NaiveDate};
use datum_core::db::Db;
use datum_core::integrity::{IntegrityKind, ListFilter, Resolution};
use datum_core::time::Zone;
use serde_json::Value;
use tempfile::TempDir;

fn datum(db: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_datum"))
        .env("DATUM_DB", db)
        .env("DATUM_HOME", db.parent().unwrap())
        .env("DATUM_CONFIG_HOME", db.parent().unwrap())
        .env("NO_COLOR", "1")
        .args(args)
        .output()
        .expect("spawn datum");
    assert!(
        out.status.success(),
        "datum {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn yesterday() -> NaiveDate {
    Local::now().date_naive() - chrono::Days::new(1)
}

/// `HH:MM` yesterday, as `-t` takes it and as the dayview's `data-at` says it.
fn at(hm: &str) -> (String, String) {
    let t = format!("{}T{hm}", yesterday());
    let naive = chrono::NaiveDateTime::parse_from_str(&format!("{t}:00"), "%Y-%m-%dT%H:%M:%S");
    let utc = Zone::host().resolve(naive.unwrap()).for_boundary();
    (t, utc.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
}

/// A day as [`marks`] reads it: its date, whether its label carries the
/// icon, and its errors as `(field, what, time_ms)`.
type Day = (String, bool, Vec<(String, String, i64)>);

/// Yesterday and today, as the dayview's JSON.
fn marks(db: &Path) -> Vec<Day> {
    let json: Value =
        serde_json::from_str(&datum(db, &["dayview", "--days", "2", "--json"])).unwrap();
    let days = json["days"].as_array().unwrap();
    days.iter()
        .map(|d| {
            let errors = d.get("errors").and_then(Value::as_array);
            let errors = errors.into_iter().flatten().map(|e| {
                let s = |k: &str| e[k].as_str().unwrap().to_string();
                (s("field"), s("what"), e["time_ms"].as_i64().unwrap())
            });
            let date = d["date"].as_str().unwrap().to_string();
            (date, d["has_error"].as_bool().unwrap(), errors.collect())
        })
        .collect()
}

fn ms(iso: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(iso)
        .unwrap()
        .timestamp_millis()
}

fn db_in(dir: &TempDir) -> std::path::PathBuf {
    dir.path().join("t.db")
}

#[test]
fn a_double_start_backfilled_onto_yesterday_marks_yesterday_not_today() {
    let dir = TempDir::new().unwrap();
    let db = db_in(&dir);
    let (ten, _) = at("10:00");
    let (eleven, eleven_utc) = at("11:00");
    datum(&db, &["start", "work", "-t", &ten]);
    datum(&db, &["start", "work", "-t", &eleven]);

    let today = Local::now().date_naive().to_string();
    let error = (
        "work".into(),
        "opened while already open".into(),
        ms(&eleven_utc),
    );
    assert_eq!(
        marks(&db),
        [
            (yesterday().to_string(), true, vec![error]),
            (today, false, vec![])
        ]
    );

    // In the picture: the day's icon by yesterday's label alone, and the
    // line and its label at 11:00, with no icon of their own (da-0w8le).
    let svg = datum(&db, &["dayview", "--days", "2"]);
    let label = |day: usize| svg.contains(&format!(r#"<g class="day-error" data-day="{day}""#));
    assert!(
        label(0) && !label(1),
        "the icon by yesterday's label only: {svg}"
    );
    assert_eq!(svg.matches(r#"class="integrity-error""#).count(), 1);
    assert!(svg.contains(&format!(
        r#"<g class="integrity-error" data-field="work" data-at="{eleven_utc}"><title>work: opened while already open</title>"#
    )));
    assert!(svg.contains(r#"class="error-line""#));
    assert!(svg.contains(r#"class="error-label""#));
    assert!(!svg.contains("error-track"));
    assert_eq!(svg.matches(r#"class="day-error""#).count(), 1);
}

#[test]
fn a_repeated_state_alone_marks_its_day() {
    let dir = TempDir::new().unwrap();
    let db = db_in(&dir);
    let (nine, _) = at("09:00");
    let (half, half_utc) = at("09:30");
    datum(&db, &["switch", "mood", "happy", "-t", &nine]);
    datum(&db, &["switch", "mood", "happy", "-t", &half]);

    let days = marks(&db);
    let what = "switched into the state it was already in";
    assert_eq!(days[0].2, [("mood".into(), what.into(), ms(&half_utc))]);
    assert!(days[0].1 && !days[1].1);
}

#[test]
fn a_resolved_warning_marks_nothing() {
    let dir = TempDir::new().unwrap();
    let db = db_in(&dir);
    let (ten, _) = at("10:00");
    let (eleven, _) = at("11:00");
    datum(&db, &["start", "work", "-t", &ten]);
    datum(&db, &["start", "work", "-t", &eleven]);
    assert!(
        marks(&db)[0].1,
        "the control: the double start marks its day"
    );

    let open = Db::open(db.to_str().unwrap()).unwrap();
    let pending = ListFilter {
        kind: Some(IntegrityKind::DoubleOpen),
        pending: Some(true),
    };
    let warning = open.list_integrity_warnings(&pending).unwrap().remove(0);
    open.resolve_integrity_warning(&warning.hid, Resolution::KeepBoth)
        .unwrap();
    drop(open);

    assert!(
        marks(&db)
            .iter()
            .all(|(_, flagged, errors)| !flagged && errors.is_empty()),
        "{:?}",
        marks(&db)
    );
}

/// `check integrity` and the dayview read one function, so they name the
/// same entries: here a stored double start, an orphan end and a live
/// repeated state.
#[test]
fn check_integrity_and_the_dayview_agree() {
    let dir = TempDir::new().unwrap();
    let db = db_in(&dir);
    for (args, hm) in [
        (&["start", "work"][..], "10:00"),
        (&["start", "work"], "11:00"),
        (&["end", "walk"], "12:00"),
        (&["switch", "mood", "happy"], "09:00"),
        (&["switch", "mood", "happy"], "09:30"),
    ] {
        let t = at(hm).0;
        datum(&db, &[args, &["-t", &t]].concat());
    }

    let check: Value =
        serde_json::from_str(&datum(&db, &["check", "integrity", "--json"])).unwrap();
    let mut checked: Vec<String> = (check["issues"].as_array().unwrap().iter())
        .flat_map(|i| i["entries"].as_array().unwrap())
        .map(|e| e["field"].as_str().unwrap().to_string())
        .collect();
    let mut drawn: Vec<String> = (marks(&db).into_iter())
        .flat_map(|(_, _, errors)| errors)
        .map(|(field, _, _)| field)
        .collect();
    checked.sort();
    drawn.sort();
    assert_eq!(checked, ["mood", "walk", "work"]);
    assert_eq!(drawn, checked);
}

/// The `integrity-error` groups `svg` draws, as `(data-field, data-at)`.
fn error_marks(svg: &str) -> Vec<(String, String)> {
    let attr = |g: &str, name: &str| {
        let from = g.find(&format!(r#"{name}=""#)).unwrap() + name.len() + 2;
        g[from..][..g[from..].find('"').unwrap()].to_string()
    };
    (svg.split(r#"<g class="integrity-error" "#).skip(1))
        .map(|g| (attr(g, "data-field"), attr(g, "data-at")))
        .collect()
}

/// The nowview marks what the dayview does, where its window reaches
/// (da-bj14t).
#[test]
fn the_nowview_marks_what_the_dayview_does_in_its_window() {
    let dir = TempDir::new().unwrap();
    let db = db_in(&dir);
    let (nine, _) = at("09:00");
    let (half, half_utc) = at("09:30");
    let (noon, _) = at("12:00");
    datum(&db, &["switch", "mood", "happy", "-t", &nine]);
    assert!(
        error_marks(&datum(&db, &["nowview", "-t", &half, "--context", "60m"])).is_empty(),
        "no findings, no marks"
    );
    datum(&db, &["switch", "mood", "happy", "-t", &half]);

    let mark = vec![("mood".to_string(), half_utc)];
    assert_eq!(error_marks(&datum(&db, &["dayview", "--days", "2"])), mark);
    let around = datum(&db, &["nowview", "-t", &half, "--context", "60m"]);
    assert_eq!(error_marks(&around), mark, "{around}");
    let later = datum(&db, &["nowview", "-t", &noon, "--context", "60m"]);
    assert!(error_marks(&later).is_empty(), "{later}");
}

/// `datum` in Berlin, where 2026-10-25's 02:00–03:00 was lived twice.
fn berlin(db: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_datum"))
        .env("TZ", "Europe/Berlin")
        .env("DATUM_DB", db)
        .env("DATUM_HOME", db.parent().unwrap())
        .env("DATUM_CONFIG_HOME", db.parent().unwrap())
        .env("NO_COLOR", "1")
        .args(args)
        .output()
        .expect("spawn datum");
    assert!(
        out.status.success(),
        "datum {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// The first `integrity-error` group's line `(y1, y2)` and label `y`.
fn error_geometry(svg: &str) -> (f64, f64, f64) {
    let g = svg
        .split(r#"<g class="integrity-error" "#)
        .nth(1)
        .expect("an error mark");
    let num = |tag: &str, name: &str| -> f64 {
        let t = &g[g.find(tag).unwrap()..];
        let from = t.find(&format!(r#" {name}=""#)).unwrap() + name.len() + 3;
        t[from..][..t[from..].find('"').unwrap()].parse().unwrap()
    };
    let line = r#"<line class="error-line""#;
    let label = r#"<text class="error-label""#;
    (num(line, "y1"), num(line, "y2"), num(label, "y"))
}

/// On a day the clock went back, a finding's line and label stay in the lane
/// of the stretch its moment is in (da-xq6cq); a plain day's line still spans
/// the band.
#[test]
fn a_finding_on_a_clock_change_day_stays_in_its_lane() {
    let dir = TempDir::new().unwrap();
    let db = db_in(&dir);
    berlin(&db, &["on", "work", "-t", "2026-10-25T01:00"]);
    berlin(&db, &["moment", "tea", "-t", "2026-10-25T02:30+02:00"]);
    // The second 02:40, at +1: work is opened while already open.
    berlin(&db, &["on", "work", "-t", "2026-10-25T02:40+01:00"]);
    berlin(&db, &["off", "work", "-t", "2026-10-25T05:00"]);

    let json: Value =
        serde_json::from_str(&berlin(&db, &["dayview", "-d", "2026-10-25", "--json"])).unwrap();
    let h = json["day_height"].as_f64().unwrap();
    let day = &json["days"][0];
    let error = &day["errors"][0];
    assert_eq!(error["time_ms"].as_i64(), Some(ms("2026-10-25T01:40:00Z")));
    let t = error["time_pos"].as_f64().unwrap();
    // The +1 stretch's lane, level before its first knot, where the finding is.
    let spans = day["spans"].as_array().unwrap();
    let plus_one = spans.iter().find(|s| s["offset_s"] == 3600).unwrap();
    let knot = plus_one["lane"][0].as_array().unwrap();
    let knot: Vec<f64> = knot.iter().map(|v| v.as_f64().unwrap()).collect();
    assert!(t <= knot[0], "the finding lies where the two lanes overlap");
    let (near, far) = (knot[1] * h, knot[2] * h);
    assert!(near > 0.0, "the +1 lane is not the whole band: {near}");

    let (y1, y2, label) = error_geometry(&berlin(&db, &["dayview", "-d", "2026-10-25"]));
    assert_eq!((y1, y2), (near, far), "the line spans the +1 lane alone");
    assert!(
        near <= label && label <= far,
        "the label {label} sits in the lane {near}–{far}"
    );

    // A day the clock did not change: the line spans the band.
    berlin(&db, &["on", "work", "-t", "2026-10-20T09:00"]);
    berlin(&db, &["on", "work", "-t", "2026-10-20T10:00"]);
    let (y1, y2, _) = error_geometry(&berlin(&db, &["dayview", "-d", "2026-10-20"]));
    assert_eq!((y1, y2), (0.0, h));
}
