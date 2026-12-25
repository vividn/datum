//! A stored time jiff's `Timestamp` can't hold, past 9999-12-30T22:00Z or in a
//! leap second, reads back, prints and is hashed as its row says (da_pkcwt3bx).
//! What is pinned here is what chrono's types gave.

use rusqlite::Connection;

fn datum(dir: &tempfile::TempDir, args: &[&str]) -> String {
    let out = crate::common::datum()
        .args(["--db", dir.path().join("t.db").to_str().unwrap()])
        .args(args)
        .env("HOME", dir.path())
        .env("DATUM_SYNC_NO_DAEMON", "1")
        .env("NO_COLOR", "1")
        .env("TZ", "Europe/Berlin")
        .output()
        .unwrap();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    assert!(out.status.success(), "{args:?}: {}", text(&out.stderr));
    text(&out.stdout)
}

/// Logs a row, stores `at` in it, and checks each way it is said: `json` by
/// `get` and `export`, `iso` by `tail --iso-times`, `slug` and `hash` once an
/// update has written it again.
fn reads_back(zone: &str, at: &str, [json, iso, clock, slug, hash]: [&str; 5]) {
    let dir = tempfile::tempdir().unwrap();
    datum(
        &dir,
        &["change", "x", "one", "-y", "-t", "10:00", "-z", zone],
    );
    let conn = Connection::open(dir.path().join("t.db")).unwrap();
    let offset = if zone == "UTC" { 0 } else { 60 };
    conn.execute(
        "UPDATE entries SET at = ?1, at_offset = ?2 WHERE field = 'x'",
        rusqlite::params![at, offset],
    )
    .unwrap();

    assert_eq!(datum(&dir, &["get", "_LAST::at"]).trim(), json);
    let row: serde_json::Value =
        serde_json::from_str(&datum(&dir, &["export", "--jsonl", "x"])).unwrap();
    assert_eq!(row["at"]["utc"], json);
    let tail = datum(&dir, &["tail", "x", "--iso-times"]);
    assert!(tail.contains(&format!(" {iso} ")), "{tail}");
    let tail = datum(&dir, &["tail", "x"]);
    assert!(tail.contains(&format!(" {clock} ")), "{tail}");

    datum(&dir, &["update", "x", "note=n"]);
    let stored: (String, String, String) = conn
        .query_row(
            "SELECT at, slug, content_hash FROM entries WHERE field = 'x'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(stored, (at.into(), slug.into(), hash.into()));
}

#[test]
fn the_calendars_last_day_reads_back() {
    reads_back(
        "Europe/Berlin",
        "9999-12-31T22:59:59.500+00:00",
        [
            "9999-12-31T22:59:59.500Z",
            "9999-12-31T23:59:59+01:00",
            "9999-12-31 23:59:59",
            "x:9999-12-31T22:59:59.500Z",
            "d1da26635bbd00e30c229aec2555df41e58af0521e0d903b765b2734d99a1841",
        ],
    );
}

#[test]
fn a_year_past_the_calendar_reads_back() {
    reads_back(
        "UTC",
        "+10240-09-12T08:00:00+00:00",
        [
            "+10240-09-12T08:00:00Z",
            "+10240-09-12T08:00:00+00:00",
            "9999-12-31 23:59:59",
            "x:+10240-09-12T08:00:00.000Z",
            "df3c2bac77105023332073952754ca27fcca00b620d5b06b053132313d96b871",
        ],
    );
}

#[test]
fn a_leap_second_reads_back() {
    reads_back(
        "UTC",
        "2016-12-31T23:59:60.250+00:00",
        [
            "2016-12-31T23:59:60.250Z",
            "2016-12-31T23:59:60+00:00",
            "2016-12-31 23:59:59",
            "x:2016-12-31T23:59:60.250Z",
            "ab03595c441dba38b6d47cac0bc0529026cffd0f48b2a0c96a51f16a05a5753c",
        ],
    );
}
