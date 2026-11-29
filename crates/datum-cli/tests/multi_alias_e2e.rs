//! End-to-end tests for multi-entry (comma-split) invocations against
//! the real `datum` binary. The bug in da-szsl was that the binary's
//! call graph skipped the `MULTI_COMMA` check — tests against the
//! library entry point (`dispatch_argv`) passed, but
//! `datum switch body vertical , switch body sit` failed at runtime
//! because `main.rs` used `parse_with_alias_resolution` + `cmd::dispatch`
//! directly. After unification (single path through
//! `parse_invocation` for both binary and tests), these tests verify
//! the canonical comma-split behavior at the actual binary level.

use datum_test_util::TmpDb;
use std::path::PathBuf;
use std::process::Command;

use rusqlite::Connection;

fn tmp_db() -> TmpDb {
    TmpDb::new("datum-multi-e2e")
}

fn run(db: &PathBuf, args: &[&str]) -> (bool, String, String) {
    let bin = env!("CARGO_BIN_EXE_datum");
    let out = Command::new(bin)
        .env("DATUM_DB", db)
        .env("NO_COLOR", "1")
        .args(args)
        .output()
        .expect("run datum");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    (out.status.success(), stdout, stderr)
}

fn live_rows(db: &PathBuf) -> Vec<(String, String, Option<String>, Option<String>)> {
    let conn = Connection::open(db).expect("open db");
    let mut stmt = conn
        .prepare(
            // The rows a command LOGGED: a field's TRACK document (da-c8mh)
            // declares it and is not one of them.
            "SELECT field, at, state, data \
             FROM entries WHERE deleted_at IS NULL \
               AND json_extract(COALESCE(extra_metadata, '{}'), '$.track') IS NULL AND field NOT IN ('spec', 'alias') \
             ORDER BY rowid",
        )
        .expect("prepare");
    stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, Option<String>>(3)?,
        ))
    })
    .expect("query")
    .map(|r| r.unwrap())
    .collect()
}

/// Acceptance #1 from da-szsl: end-to-end binary path. Two `switch
/// body` sides should collapse to one row whose state is the JSON
/// array `["vertical", "sit"]` via same-field merge (da-gh0.C).
///
/// Pre-fix this failed with the parser rejecting the bare `,` token
/// at switch's positional slot: "trailing positional ',' is not a
/// valid duration". The binary skipped the multi-comma check
/// entirely.
#[test]
fn binary_same_field_two_switches_merges_to_parallel_state() {
    let db = tmp_db();

    let (ok, _stdout, stderr) = run(
        &db,
        &["switch", "body", "vertical", ",", "switch", "body", "sit"],
    );
    assert!(
        ok,
        "binary must succeed on comma-split argv; stderr={stderr}"
    );

    let rows = live_rows(&db);
    assert_eq!(
        rows.len(),
        1,
        "same-field merge yields one row, got {} rows: {rows:?}",
        rows.len()
    );
    let state_json: serde_json::Value =
        serde_json::from_str(rows[0].2.as_ref().expect("state set")).unwrap();
    assert_eq!(state_json, serde_json::json!(["vertical", "sit"]));
}

/// Acceptance #2: `dm occur foo , occur bar` writes two rows with the
/// same `at` and distinct fields.
#[test]
fn binary_two_occurs_different_fields_yields_two_rows() {
    let db = tmp_db();

    let (ok, _stdout, stderr) = run(&db, &["occur", "foo", ",", "occur", "bar"]);
    assert!(ok, "binary must succeed; stderr={stderr}");

    let rows = live_rows(&db);
    assert_eq!(rows.len(), 2, "expected two rows, got {rows:?}");
    assert_eq!(rows[0].1, rows[1].1, "shared at");
    let fields: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    assert!(fields.contains(&"foo") && fields.contains(&"bar"));
}

/// Acceptance #3: declared multi-alias `oov = switch body vertical ,
/// switch body sit`. Invoking `dm oov` collapses via same-field merge
/// to the parallel-state row.
#[test]
fn binary_declared_multi_alias_expands_to_two_sides() {
    let db = tmp_db();

    // Register the alias first.
    let (ok, _, stderr) = run(
        &db,
        &[
            "alias",
            "set",
            "oov",
            "switch body vertical , switch body sit",
        ],
    );
    assert!(ok, "alias set should succeed; stderr={stderr}");

    // Invoke it.
    let (ok, _, stderr) = run(&db, &["oov"]);
    assert!(ok, "alias invocation should succeed; stderr={stderr}");

    let rows = live_rows(&db);
    assert_eq!(rows.len(), 1, "same-field merge → one row, got {rows:?}");
    let state_json: serde_json::Value =
        serde_json::from_str(rows[0].2.as_ref().expect("state set")).unwrap();
    assert_eq!(state_json, serde_json::json!(["vertical", "sit"]));
}

/// Acceptance #5 (negative): `dm switch body vertical,sit` (no
/// whitespace around the comma) is a single token, not a multi-split
/// trigger. Writes one row whose state is the literal string
/// `vertical,sit` — except `switch` arrays comma-separated states
/// into `["vertical", "sit"]` at S12 (da-u4k.12). Either way, this
/// must be a single-row write (no second row).
#[test]
fn binary_glued_comma_does_not_trigger_multi() {
    let db = tmp_db();

    let (ok, _, stderr) = run(&db, &["switch", "body", "vertical,sit"]);
    assert!(ok, "binary should succeed on glued comma; stderr={stderr}");

    let rows = live_rows(&db);
    assert_eq!(
        rows.len(),
        1,
        "glued comma is one shell token, not a multi-trigger; got {rows:?}"
    );
}

/// da-oe3so: a comma touching one side only is neither form — it was
/// read as the state and a duration («invalid dur value», about a word
/// nobody typed). It is refused by name, with both real forms, and
/// writes nothing; the glued form, the standalone form and a comma
/// inside a value are untouched.
#[test]
fn binary_one_sided_comma_is_refused_naming_both_forms() {
    let db = tmp_db();

    let (ok, _, stderr) = run(&db, &["switch", "body", "vertical,sit"]);
    assert!(ok, "glued comma is one parallel state; stderr={stderr}");
    for argv in [
        ["switch", "body", "vertical", ",sit"],
        ["switch", "body", "vertical,", "sit"],
    ] {
        let (ok, _, stderr) = run(&db, &argv);
        assert!(!ok, "{argv:?} must be refused");
        assert!(
            stderr.contains("comma touches one side only")
                && stderr.contains("`vertical,sit` is one parallel state")
                && stderr.contains("`<command> , <command>`"),
            "{argv:?} names the typo and both forms: {stderr}"
        );
    }
    assert_eq!(live_rows(&db).len(), 1, "a refused typo writes nothing");

    let (ok, _, stderr) = run(
        &db,
        &["switch", "body", "vertical", ",", "switch", "body", "sit"],
    );
    assert!(ok, "standalone comma is two sides; stderr={stderr}");
    let (ok, _, stderr) = run(&db, &["occur", "coffee", "tags=a,b"]);
    assert!(ok, "a comma inside a value is untouched; stderr={stderr}");
    let rows = live_rows(&db);
    assert_eq!(rows.len(), 3, "{rows:?}");
    let data: serde_json::Value = serde_json::from_str(rows[2].3.as_ref().unwrap()).unwrap();
    assert_eq!(data["tags"], serde_json::json!(["a", "b"]));
}

/// Acceptance #6 (regression): existing single-row scenarios still
/// route through the standard path without engaging the multi
/// collector.
#[test]
fn binary_single_row_switch_unchanged() {
    let db = tmp_db();

    let (ok, _, stderr) = run(&db, &["switch", "body", "vertical"]);
    assert!(ok, "single-row switch should succeed; stderr={stderr}");

    let rows = live_rows(&db);
    assert_eq!(rows.len(), 1);
    let state_json: serde_json::Value =
        serde_json::from_str(rows[0].2.as_ref().expect("state set")).unwrap();
    assert_eq!(state_json, serde_json::json!("vertical"));
}

/// Sanity: a parse error on a side should propagate without writing
/// anything. Leading empty side is the canonical Section M case —
/// the splitter errors before any dispatch runs.
#[test]
fn binary_leading_empty_side_errors_and_writes_nothing() {
    let db = tmp_db();

    let (ok, _, _stderr) = run(&db, &[",", "switch", "body", "vertical"]);
    assert!(!ok, "leading-empty-side argv should fail");

    // DB may not even exist yet — if it does, no rows.
    if db.exists() {
        let rows = live_rows(&db);
        assert!(rows.is_empty(), "rollback leaves no rows: {rows:?}");
    }
}

/// da-wie4: per-side `--show` flags must attach to their own row, not a
/// neighbor's. Pins the render-pairing invariant — the per-side
/// `OutputArgs` bucketing (`leftmost_output_per_group`) now uses core's
/// canonical `merge_group_key`, so the silenced side stays silent and
/// the default side renders, regardless of side order.
#[test]
fn binary_per_side_show_flags_attach_to_own_row() {
    let db = tmp_db();

    // Side 1 (body) silenced; side 2 (environment) renders by default.
    let (ok, stdout, stderr) = run(
        &db,
        &[
            "switch",
            "body",
            "vertical",
            "--show",
            "none",
            ",",
            "switch",
            "environment",
            "outside",
        ],
    );
    assert!(
        ok,
        "multi with per-side --show must succeed; stderr={stderr}"
    );
    assert!(
        stdout.contains("environment:"),
        "default side must render its CREATE header: {stdout:?}"
    );
    assert!(
        !stdout.contains("body:"),
        "--show none side must stay silent: {stdout:?}"
    );

    // Mirror image: silence follows the flag, not the position.
    let db2 = tmp_db();
    let (ok, stdout, stderr) = run(
        &db2,
        &[
            "switch",
            "body",
            "vertical",
            ",",
            "switch",
            "environment",
            "outside",
            "--show",
            "none",
        ],
    );
    assert!(ok, "mirror invocation must succeed; stderr={stderr}");
    assert!(
        stdout.contains("body:"),
        "default side must render its CREATE header: {stdout:?}"
    );
    assert!(
        !stdout.contains("environment:"),
        "--show none side must stay silent: {stdout:?}"
    );
}

/// da-wie4 companion: when two sides merge into one row (same field +
/// at), the *leftmost* contributing side's flags drive the
/// merged row's render — `--show none` on the left silences the whole
/// merged row even though the right side asked for `--show all`.
///
/// Both sides carry a `--show` flag deliberately: with the flag on only
/// one side, `side_has_dur_signal` (datum-parse alias/expand.rs) counts
/// the flag's value as a bare positional and mis-collapses the comma
/// into a BlockSwitch "then"-chain (filed as da-k8fq);
/// symmetric flags keep the multi-entry split this test is pinning.
#[test]
fn binary_same_field_merge_leftmost_show_flag_wins() {
    let db = tmp_db();

    let (ok, stdout, stderr) = run(
        &db,
        &[
            "switch", "body", "vertical", "--show", "none", ",", "switch", "body", "sit", "--show",
            "all",
        ],
    );
    assert!(
        ok,
        "merge with leftmost --show none must succeed; stderr={stderr}"
    );
    assert_eq!(live_rows(&db).len(), 1, "same-field merge yields one row");
    assert!(
        stdout.trim().is_empty(),
        "leftmost side's --show none must silence the merged row: {stdout:?}"
    );
}

/// The last body row: state, dur, following_state, verb, data.
fn body_row(db: &PathBuf) -> [Option<String>; 5] {
    let conn = Connection::open(db).expect("open db");
    conn.query_row(
        "SELECT state, dur, following_state, verb, data FROM entries \
         WHERE deleted_at IS NULL AND field = 'body' ORDER BY rowid DESC LIMIT 1",
        [],
        |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?]),
    )
    .expect("a body row")
}

/// A db with `run` = `switch body run` and `stretch` = `switch body
/// stretch`, plus `extra` aliases.
fn aliased_db(extra: &[(&str, &str)]) -> TmpDb {
    let db = tmp_db();
    let base = [
        ("run", "switch body run"),
        ("stretch", "switch body stretch"),
    ];
    for (name, body) in base.iter().chain(extra) {
        let (ok, _, stderr) = run(&db, &["alias", "set", name, body]);
        assert!(ok, "alias set {name}: {stderr}");
    }
    db
}

fn s(v: &str) -> Option<String> {
    Some(v.to_string())
}

/// da-cze5g: an alias's sides merge exactly as the same sides typed.
/// `rans 10` was a parallel `["run","stretch"]` with dur MOMENT: the `-m
/// -k distanceKm` it gives `run` is that alias's trailing, which the walk
/// of `10` did not see, so 10 went to both sides as a duration.
#[test]
fn binary_alias_sides_merge_as_typed() {
    let point = [
        s("\"run\""),
        s("MOMENT"),
        s("\"stretch\""),
        s("point-switch"),
        s(r#"{"distanceKm":10}"#),
    ];
    let parallel = [s(r#"["run","stretch"]"#), None, None, s("switch"), None];
    let typed: [(&[&str], _); 4] = [
        (&["run", "-m", "distanceKm=10", ",", "stretch"], &point),
        (
            &[
                "switch",
                "body",
                "run",
                "-m",
                "distanceKm=10",
                ",",
                "switch",
                "body",
                "stretch",
            ],
            &point,
        ),
        (&["run", ",", "stretch"], &parallel),
        (
            &["switch", "body", "run", ",", "switch", "body", "stretch"],
            &parallel,
        ),
    ];
    for (args, want) in typed {
        let db = aliased_db(&[]);
        let (ok, _, stderr) = run(&db, args);
        assert!(ok, "{args:?}: {stderr}");
        assert_eq!(&body_row(&db), want, "{args:?}");
    }
    let db = aliased_db(&[("rans", "run -m -k distanceKm , stretch"), ("rr", "rans")]);
    for args in [
        &["rans", "10"][..],
        &["rr", "10"],
        &["rans", "10", "-y", "-t", "10:40"],
    ] {
        let (ok, _, stderr) = run(&db, args);
        assert!(ok, "{args:?}: {stderr}");
        assert_eq!(body_row(&db), point, "{args:?}");
    }
}

/// da-cze5g (vividn, 2026-10-12): a bare `,` separates sides, each a
/// command, at the top level and in an alias alike; a parallel state is
/// `run,stretch`, no spaces.
#[test]
fn binary_bare_comma_side_must_be_a_command() {
    let db = aliased_db(&[("rb", "switch body run -m , stretchy")]);
    for args in [
        &["switch", "body", "run", "-m", ",", "stretchy"][..],
        &["rb"],
    ] {
        let (ok, _, stderr) = run(&db, args);
        assert!(!ok && stderr.contains("stretchy"), "{args:?}: {stderr}");
    }
    assert!(live_rows(&db).is_empty(), "{:?}", live_rows(&db));
    let (ok, _, stderr) = run(&db, &["switch", "body", "run,stretch"]);
    assert!(ok, "{stderr}");
    assert_eq!(body_row(&db)[0], s(r#"["run","stretch"]"#));
}

/// The minute `field`'s newest row stands at, since the epoch.
fn minute(db: &PathBuf, field: &str) -> i64 {
    Connection::open(db)
        .expect("open db")
        .query_row(
            "SELECT strftime('%s', at) / 60 FROM entries \
             WHERE deleted_at IS NULL AND field = ?1 ORDER BY rowid DESC LIMIT 1",
            [field],
            |r| r.get(0),
        )
        .expect("a row")
}

/// da-x34md: a side's `-t` is that side's (da-gh0 Rule 4), in either
/// order; the first side's `-t` was applied to every side, and a later
/// side's dropped without a word.
#[test]
fn binary_each_side_keeps_its_own_time() {
    for args in [
        &[
            "occur", "tea", "-y", "-t", "9:00", ",", "switch", "mood", "calm", "-y", "-t", "9:10",
        ][..],
        &[
            "switch", "mood", "calm", "-y", "-t", "9:10", ",", "occur", "tea", "-y", "-t", "9:00",
        ],
    ] {
        let db = tmp_db();
        let (ok, _, stderr) = run(&db, args);
        assert!(ok, "{args:?}: {stderr}");
        assert_eq!(minute(&db, "mood") - minute(&db, "tea"), 10, "{args:?}");
    }
}

/// A block side's own `-t` is its end, the span before it, as alone.
#[test]
fn binary_a_block_side_keeps_its_own_time() {
    let db = tmp_db();
    let args = [
        "start", "walk", "-y", "-t", "10:00", "30m", ",", "occur", "cake", "-y", "-t", "10:05",
    ];
    let (ok, _, stderr) = run(&db, &args);
    assert!(ok, "{stderr}");
    assert_eq!(minute(&db, "cake") - minute(&db, "walk"), 5);
}

/// A side naming no time takes the first side's, wherever it stands.
#[test]
fn binary_a_side_with_no_time_takes_the_first_sides() {
    let db = tmp_db();
    let args = [
        "occur", "tea", "-y", "-t", "9:00", ",", "occur", "cake", ",", "occur", "pie", "-y", "-t",
        "9:30",
    ];
    let (ok, _, stderr) = run(&db, &args);
    assert!(ok, "{stderr}");
    assert_eq!(minute(&db, "cake"), minute(&db, "tea"));
    assert_eq!(minute(&db, "pie") - minute(&db, "tea"), 30);
}

/// da-fz5v7: an untimed `record` or `remark` takes no other side's time,
/// before it or after; the timed sides still share the first timed one's.
#[test]
fn binary_an_untimed_side_takes_no_time() {
    let db = tmp_db();
    let args = [
        "record", "word", "x", ",", "moment", "tea", "-y", "-t", "9:00", ",", "remark", "word",
        "hi", ",", "moment", "cake",
    ];
    let (ok, _, stderr) = run(&db, &args);
    assert!(ok, "{stderr}");
    let untimed: i64 = Connection::open(&db)
        .expect("open db")
        .query_row(
            "SELECT count(*) FROM entries WHERE field = 'word' AND at IS NULL",
            [],
            |r| r.get(0),
        )
        .expect("a count");
    assert_eq!(untimed, 2);
    assert_eq!(minute(&db, "cake"), minute(&db, "tea"));
}

/// da-qdw1n: untimed entries share no instant, so two with a state stay two;
/// two of one id are refused, as two without a state are.
#[test]
fn binary_untimed_sides_with_a_state_stay_apart() {
    let db = tmp_db();
    let (ok, _, stderr) = run(
        &db,
        &[
            "record", "w", "x", "state=a", ",", "record", "w", "y", "state=b",
        ],
    );
    assert!(ok, "{stderr}");
    let states: Vec<_> = live_rows_untimed(&db, "w");
    assert_eq!(
        states,
        [
            ("w:x".to_string(), "\"a\"".to_string()),
            ("w:y".to_string(), "\"b\"".to_string())
        ]
    );

    let (ok, _, stderr) = run(
        &db,
        &[
            "record", "w", "z", "state=a", ",", "record", "w", "z", "state=b",
        ],
    );
    assert!(!ok && stderr.contains("w:z"), "{stderr}");
    assert_eq!(live_rows_untimed(&db, "w").len(), 2);
}

fn live_rows_untimed(db: &PathBuf, field: &str) -> Vec<(String, String)> {
    let conn = Connection::open(db).expect("open db");
    let mut stmt = conn
        .prepare(
            "SELECT slug, state FROM entries \
             WHERE field = ?1 AND at IS NULL AND deleted_at IS NULL ORDER BY slug",
        )
        .expect("prepare");
    stmt.query_map([field], |r| Ok((r.get(0)?, r.get(1)?)))
        .expect("query")
        .map(|r| r.unwrap())
        .collect()
}

/// A call-site `-q` reaches every side of the alias, and each reads it
/// from the line's one `now`, so the sides stand at one instant to the
/// nanosecond, not each at its own reading of the clock.
#[test]
fn binary_a_flag_every_side_has_names_one_instant() {
    let db = aliased_db(&[("oov", "switch environment outside , occur caffeine")]);
    let (ok, _, stderr) = run(&db, &["oov", "-q"]);
    assert!(ok, "{stderr}");
    let times: Vec<String> = live_rows(&db).into_iter().map(|r| r.1).collect();
    assert_eq!(times.len(), 2, "{times:?}");
    assert_eq!(times[0], times[1]);
}

/// da-2mg58: a timeless entry's id is its create time to the millisecond, and
/// each side of a line gets one of its own. `-T` sides read one clock, and
/// remarks prepared within a millisecond did too. `reparse` anchors each
/// `*_time` value on that create time, so it finds nothing to change.
#[test]
fn binary_timeless_sides_of_one_field_each_write_an_entry() {
    let db = tmp_db();
    let lines = [
        "moment w -T next_date=+7 , moment w -T next_date=+7 , moment w -T next_date=+7",
        "remark w a=1 , remark w a=2",
    ];
    for line in lines {
        let (ok, _, stderr) = run(&db, &line.split(' ').collect::<Vec<_>>());
        assert!(ok, "{line}: {stderr}");
    }
    let conn = Connection::open(&*db).expect("open db");
    let mut stmt = conn
        .prepare("SELECT hid FROM entries WHERE field = 'w'")
        .unwrap();
    let hids: Vec<String> = (stmt.query_map([], |r| r.get(0)).unwrap())
        .map(Result::unwrap)
        .collect();
    assert_eq!(hids.len(), 5);
    let mut reparse = vec!["reparse"];
    reparse.extend(hids.iter().map(String::as_str));
    let (ok, stdout, stderr) = run(&db, &reparse);
    assert!(ok, "{stderr}");
    assert!(!stdout.contains("next_date"), "{stdout}{stderr}");
}
