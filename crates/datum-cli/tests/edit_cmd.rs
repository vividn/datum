//! `datum edit` with no id edits `_LAST` (da-llcb7), and a stale `_LAST`
//! asks first, as `update` does.

use datum_core::db::Db;
use datum_parse::time::{now_timestamp, TimestampExt};
use jiff::SignedDuration;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Output, Stdio};

/// `datum <args>` as a process on `dir/e.db`, with `input` on stdin and an
/// editor that copies the file it is handed to `dir/opened.json`.
fn run_bin(dir: &Path, args: &[&str], input: &str) -> Output {
    use std::io::Write;
    let editor = dir.join("editor.sh");
    std::fs::write(
        &editor,
        format!(
            "#!/bin/sh\ncp \"$1\" '{}'\n",
            dir.join("opened.json").display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&editor, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut child = crate::common::datum()
        .env("DATUM_DB", dir.join("e.db"))
        .env("DATUM_HOME", dir.join("home"))
        .env("DATUM_CONFIG_HOME", dir.join("home"))
        .env("DATUM_EDITOR", &editor)
        .env("NO_COLOR", "1")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn datum");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().expect("wait datum")
}

fn seed(dir: &Path) {
    for args in [&["occur", "coffee"][..], &["switch", "mood", "happy"]] {
        assert!(run_bin(dir, args, "").status.success(), "{args:?}");
    }
}

/// `datum edit tea` with an editor that runs `sed` on the file.
fn edit_tea(dir: &Path, sed: &str) -> Output {
    edit_with(dir, "tea", sed)
}

fn edit_with(dir: &Path, id: &str, sed: &str) -> Output {
    let editor = dir.join("sed.sh");
    std::fs::write(&editor, format!("#!/bin/sh\nsed -i '{sed}' \"$1\"\n")).unwrap();
    std::fs::set_permissions(&editor, std::fs::Permissions::from_mode(0o755)).unwrap();
    crate::common::datum()
        .env("DATUM_DB", dir.join("e.db"))
        .env("DATUM_HOME", dir.join("home"))
        .env("DATUM_CONFIG_HOME", dir.join("home"))
        .env("DATUM_EDITOR", &editor)
        .args(["edit", id])
        .stdin(Stdio::null())
        .output()
        .expect("spawn datum")
}

/// [`edit_tea`] setting the zone to `zone`, and the row's time after it.
fn edit_zone(dir: &Path, zone: &str) -> (Output, (String, Option<String>, i32)) {
    let sed = format!("s|\"timezone\": [^,]*|\"timezone\": \"{zone}\"|");
    (edit_tea(dir, &sed), tea_time(dir))
}

fn tea_time(dir: &Path) -> (String, Option<String>, i32) {
    Db::open(dir.join("e.db").to_str().unwrap())
        .unwrap()
        .conn()
        .query_row(
            "SELECT at, at_tz, at_offset FROM entries WHERE field = 'tea'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap()
}

/// `tea` at 10:00 in Berlin, whose +2 no other zone below shares.
fn seed_tea(dir: &Path) -> String {
    let args = [
        "occur",
        "tea",
        "-t",
        "2026-06-02T10:00",
        "-z",
        "Europe/Berlin",
    ];
    assert!(run_bin(dir, &args, "").status.success());
    tea_time(dir).0
}

/// `tea` as a v2 import holds it, in a zone that is none, at +1.
fn import_tea_in_mars(dir: &Path) {
    let time = serde_json::json!({"utc": "2025-01-01T09:34:00.000Z", "o": 1, "tz": "Mars"});
    let doc = serde_json::json!({
        "_id": "tea:2025-01-01T09:34:00.000Z",
        "_rev": "1-synthetic",
        "data": {"occurTime": time, "field": "tea"},
        "meta": {
            "humanId": "syn0001",
            "createTime": time,
            "modifyTime": time,
            "idStructure": "%field%:%occurTime%",
        },
    });
    let backup = dir.join("backup.json");
    let body = serde_json::json!({"backupTime": "2025-02-02T12:26:32.488Z", "docs": [doc]});
    std::fs::write(&backup, body.to_string()).unwrap();
    let import = ["db", "v2import", "--from", backup.to_str().unwrap()];
    assert!(run_bin(dir, &import, "").status.success());
}

#[test]
fn a_name_that_is_no_zone_is_refused_and_nothing_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let utc = seed_tea(tmp.path());

    for bad in ["Mars", ""] {
        let (out, row) = edit_zone(tmp.path(), bad);
        assert!(!out.status.success(), "{bad:?} must be refused: {out:?}");
        assert_eq!(row, (utc.clone(), Some("Europe/Berlin".into()), 120));
    }
    let (out, _) = edit_zone(tmp.path(), "Asia/Tokio");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("Asia/Tokyo"),
        "offers the nearest: {stderr}"
    );
}

#[test]
fn a_zone_is_stored_as_z_stores_it_and_the_instant_stands() {
    let tmp = tempfile::tempdir().unwrap();
    let utc = seed_tea(tmp.path());

    for (typed, zone, offset) in [
        ("asia/tokyo", Some("Asia/Tokyo"), 540),
        ("UTC+5:30", None, 330),
        ("-3", None, -180),
        ("UTC", Some("UTC"), 0),
    ] {
        let (out, row) = edit_zone(tmp.path(), typed);
        assert!(out.status.success(), "{typed}: {out:?}");
        assert_eq!(
            row,
            (utc.clone(), zone.map(String::from), offset),
            "{typed}"
        );
    }
}

#[test]
fn a_row_already_holding_a_bad_zone_can_be_edited_and_repaired() {
    let tmp = tempfile::tempdir().unwrap();
    import_tea_in_mars(tmp.path());
    let utc = tea_time(tmp.path()).0;

    // Left as it is, the edit of something else goes through.
    let out = edit_tea(tmp.path(), "s|\"state\": [^,]*|\"state\": \"hot\"|");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(tea_time(tmp.path()).1.as_deref(), Some("Mars"));

    let (out, row) = edit_zone(tmp.path(), "Europe/Paris");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(row, (utc, Some("Europe/Paris".into()), 60));
}

/// da-i35uc: a moved instant takes its zone's offset there, with the zone
/// changed in the same edit or not, and `check tz` finds nothing.
#[test]
fn a_moved_instant_takes_its_zones_offset_there() {
    let tmp = tempfile::tempdir().unwrap();
    seed_tea(tmp.path());

    let out = edit_tea(tmp.path(), "s|\"utc\": \"2026-06-02|\"utc\": \"2026-12-02|");
    assert!(out.status.success(), "{out:?}");
    let (utc, zone, offset) = tea_time(tmp.path());
    assert!(utc.starts_with("2026-12-02"), "{utc}");
    assert_eq!((zone.as_deref(), offset), (Some("Europe/Berlin"), 60));
    let check = run_bin(tmp.path(), &["check", "tz"], "");
    assert!(check.status.success(), "{check:?}");

    let out = edit_tea(
        tmp.path(),
        "s|\"utc\": \"2026-12-02|\"utc\": \"2026-06-02|; \
         s|\"timezone\": [^,]*|\"timezone\": \"America/Chicago\"|",
    );
    assert!(out.status.success(), "{out:?}");
    let (utc, zone, offset) = tea_time(tmp.path());
    assert!(utc.starts_with("2026-06-02"), "{utc}");
    assert_eq!((zone.as_deref(), offset), (Some("America/Chicago"), -300));
}

/// da_y3u2ynto: the offset follows a zone that resolves, so one edited alone
/// against it is refused and nothing changes; a bad zone's is the person's.
#[test]
fn an_offset_edited_against_its_zone_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let utc = seed_tea(tmp.path());

    let out = edit_tea(
        tmp.path(),
        "s|\"offset_minutes\": 120|\"offset_minutes\": 60|",
    );
    assert!(!out.status.success(), "{out:?}");
    assert_eq!(
        tea_time(tmp.path()),
        (utc, Some("Europe/Berlin".into()), 120)
    );

    let tmp = tempfile::tempdir().unwrap();
    import_tea_in_mars(tmp.path());
    let out = edit_tea(
        tmp.path(),
        "s|\"offset_minutes\": 60|\"offset_minutes\": 120|",
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(tea_time(tmp.path()).2, 120);
}

/// A zone the edit left stays even where it cannot be read, so a row holding a
/// bad one still takes a new instant, keeping the offset it has.
#[test]
fn a_bad_zone_left_keeps_its_offset_as_the_instant_moves() {
    let tmp = tempfile::tempdir().unwrap();
    import_tea_in_mars(tmp.path());

    let out = edit_tea(tmp.path(), "s|\"utc\": \"2025-01-01|\"utc\": \"2025-07-01|");
    assert!(out.status.success(), "{out:?}");
    let (utc, zone, offset) = tea_time(tmp.path());
    assert!(utc.starts_with("2025-07-01"), "{utc}");
    assert_eq!((zone.as_deref(), offset), (Some("Mars"), 60));
}

/// da-i35uc: a zone the neighbours gave is a guess until it is stated, and
/// an edit changing it states it; any other edit leaves the marker.
#[test]
fn an_edit_changing_the_zone_drops_the_neighbours_marker() {
    let tmp = tempfile::tempdir().unwrap();
    for day in [12, 13, 14, 16, 17, 18] {
        let date = format!("2024-06-{day}");
        let z = ["occur", "coffee", "-z", "Pacific/Chatham", "-d", &date];
        assert!(
            run_bin(tmp.path(), &[&z[..], &["-t", "12:00"]].concat(), "")
                .status
                .success()
        );
    }
    let tea = ["occur", "tea", "-d", "2024-06-15", "-t", "12:00"];
    assert!(run_bin(tmp.path(), &tea, "").status.success());
    let meta = || -> Option<String> {
        Db::open(tmp.path().join("e.db").to_str().unwrap())
            .unwrap()
            .conn()
            .query_row(
                "SELECT extra_metadata FROM entries WHERE field = 'tea'",
                [],
                |r| r.get(0),
            )
            .unwrap()
    };
    assert_eq!(meta().as_deref(), Some(r#"{"tz_from":"neighbours"}"#));

    let out = edit_tea(tmp.path(), "s|\"utc\": \"2024-06-14|\"utc\": \"2024-06-13|");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(meta().as_deref(), Some(r#"{"tz_from":"neighbours"}"#));

    let (out, _) = edit_zone(tmp.path(), "Asia/Tokyo");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(meta(), None);
}

/// The field `edit` opened, read back from the editor's copy.
fn opened_field(dir: &Path) -> serde_json::Value {
    let opened: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("opened.json")).unwrap()).unwrap();
    opened["field"].clone()
}

/// coffee's one live entry, logged again until its hid has a start a log
/// keeps as a field's name: `(hid, field)`.
fn coffee_with_a_field_starting(dir: &Path) -> (String, String) {
    crate::field_prefix::a_hid_with_a_field_starting(|| {
        let db = || Db::open(dir.join("e.db").to_str().unwrap()).unwrap();
        if let Ok(old) = db().conn().query_row(
            "SELECT hid FROM entries WHERE field = 'coffee' AND deleted_at IS NULL",
            [],
            |r| r.get::<_, String>(0),
        ) {
            assert!(run_bin(dir, &["delete", &old], "").status.success());
        }
        assert!(run_bin(dir, &["occur", "coffee"], "").status.success());
        db().conn()
            .query_row(
                "SELECT hid FROM entries WHERE field = 'coffee' AND deleted_at IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap()
    })
}

/// da-o995g: a field wins over a hid it only starts, as in `get`, and a
/// whole hid is still its entry though a field's name starts with it.
#[test]
fn a_field_wins_over_a_hid_it_only_starts() {
    let tmp = tempfile::tempdir().unwrap();
    let (hid, short) = coffee_with_a_field_starting(tmp.path());
    let short = short.as_str();
    let longer = format!("{hid}x");
    for field in [short, &longer] {
        let out = run_bin(tmp.path(), &["occur", field], "");
        assert!(out.status.success(), "{out:?}");
    }

    let out = run_bin(tmp.path(), &["edit", short], "");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(opened_field(tmp.path()), short);

    let out = run_bin(tmp.path(), &["edit", &hid], "");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(opened_field(tmp.path()), "coffee");
}

/// da-d86vo: every command taking an entry's place reads a field the same
/// way, as its NEWEST entry, though a hid starts with the field's name.
#[test]
fn update_history_why_and_edit_take_a_fields_newest_entry() {
    let tmp = tempfile::tempdir().unwrap();
    let (_, field) = coffee_with_a_field_starting(tmp.path());
    let field = field.as_str();
    let db = || Db::open(tmp.path().join("e.db").to_str().unwrap()).unwrap();
    let hid_of = |sql: &str| -> String { db().conn().query_row(sql, [], |r| r.get(0)).unwrap() };
    for t in ["09:00", "11:00"] {
        let out = run_bin(tmp.path(), &["occur", field, "-y", "-t", t], "");
        assert!(out.status.success(), "{out:?}");
    }
    let newest = hid_of(&format!(
        "SELECT hid FROM entries WHERE field = '{field}' ORDER BY at DESC LIMIT 1"
    ));

    let out = run_bin(tmp.path(), &["edit", field], "");
    assert!(out.status.success(), "{out:?}");
    let opened: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(tmp.path().join("opened.json")).unwrap())
            .unwrap();
    let at = db().get_entry(&newest).unwrap().at.unwrap().utc();
    assert_eq!(opened["at"]["utc"], serde_json::json!(at), "edit: {opened}");

    for cmd in ["history", "why"] {
        let out = run_bin(tmp.path(), &[cmd, field], "");
        assert!(out.status.success(), "{cmd}: {out:?}");
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.contains(&newest[..7]), "{cmd}: {stdout}");
    }

    let out = run_bin(tmp.path(), &["update", field, "cups=2"], "");
    assert!(out.status.success(), "{out:?}");
    let updated = hid_of("SELECT hid FROM entries WHERE json_extract(data, '$.cups') = 2");
    assert_eq!(updated, newest, "update");
}

#[test]
fn a_bare_edit_opens_the_last_entry() {
    let tmp = tempfile::tempdir().unwrap();
    seed(tmp.path());

    let out = run_bin(tmp.path(), &["edit"], "");
    assert!(out.status.success(), "{out:?}");
    let opened: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(tmp.path().join("opened.json")).unwrap())
            .unwrap();
    assert_eq!(opened["field"], "mood");
    assert_eq!(opened["state"], "happy");
}

#[test]
fn a_stale_last_asks_first_and_a_no_opens_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    seed(tmp.path());
    Db::open(tmp.path().join("e.db").to_str().unwrap())
        .unwrap()
        .conn()
        .execute(
            "UPDATE last_docs SET time = ?1",
            [(now_timestamp() - SignedDuration::from_mins(16)).to_rfc3339()],
        )
        .unwrap();

    let out = run_bin(tmp.path(), &["edit"], "n\n");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("[Y/n]"), "a stale _LAST must ask: {stderr}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("Aborted."));
    assert!(!tmp.path().join("opened.json").exists(), "no editor ran");

    // Named, the entry opens without asking.
    let out = run_bin(tmp.path(), &["edit", "coffee"], "");
    assert!(out.status.success(), "{out:?}");
    assert!(!String::from_utf8_lossy(&out.stderr).contains("[Y/n]"));
    assert!(tmp.path().join("opened.json").exists());
}

fn tea_place(dir: &Path) -> (Option<f64>, Option<f64>) {
    Db::open(dir.join("e.db").to_str().unwrap())
        .unwrap()
        .conn()
        .query_row(
            "SELECT lat, lon FROM entries WHERE field = 'tea'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}

/// [`edit_tea`] setting `key` to `v`.
fn edit_place(dir: &Path, key: &str, v: &str) -> Output {
    edit_tea(dir, &format!("s|\"{key}\": [^,]*|\"{key}\": {v}|"))
}

/// da-4onoa: an edit's `lat` and `lon` are a place on Earth, as an import's
/// are (da-qpuh8): past ±90 or ±180 is refused, naming the key and the value,
/// and the entry stays as it was.
#[test]
fn a_lat_or_lon_off_the_earth_is_refused_and_nothing_changes() {
    let tmp = tempfile::tempdir().unwrap();
    seed_tea(tmp.path());
    for (k, v) in [
        ("lat", "1000"),
        ("lat", "-91"),
        ("lon", "181"),
        ("lon", "-500"),
    ] {
        let out = edit_place(tmp.path(), k, v);
        assert!(!out.status.success(), "{k} {v} must be refused: {out:?}");
        let said = format!("`{k}` is {v}, outside");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(&said), "{said}\n{stderr}");
        assert_eq!(tea_place(tmp.path()), (None, None), "{k} {v}");
    }
    for (k, v, want) in [
        ("lat", "52.52", (Some(52.52), None)),
        ("lon", "13.405", (Some(52.52), Some(13.405))),
        ("lat", "90", (Some(90.0), Some(13.405))),
        ("lon", "-180", (Some(90.0), Some(-180.0))),
        ("lat", "-0", (Some(-0.0), Some(-180.0))),
    ] {
        let out = edit_place(tmp.path(), k, v);
        assert!(out.status.success(), "{k} {v}: {out:?}");
        assert_eq!(tea_place(tmp.path()), want, "{k} {v}");
    }
}

/// A row already off the Earth (written before the check) stays editable: the
/// check reads only a place the edit changes, as a zone left stays.
#[test]
fn a_row_already_off_the_earth_can_be_edited_and_repaired() {
    let tmp = tempfile::tempdir().unwrap();
    seed_tea(tmp.path());
    // A backup's row carries its lat whole, as a restore writes it back.
    let backup = tmp.path().join("b.jsonl");
    let path = backup.to_str().unwrap();
    assert!(run_bin(tmp.path(), &["db", "backup", path], "")
        .status
        .success());
    let lines: Vec<String> = std::fs::read_to_string(&backup)
        .unwrap()
        .lines()
        .map(|l| {
            let mut row: serde_json::Value = serde_json::from_str(l).unwrap();
            if row["field"] == "tea" {
                row["lat"] = 1000.into();
            }
            row.to_string()
        })
        .collect();
    std::fs::write(&backup, lines.join("\n") + "\n").unwrap();
    let restore = ["db", "restore", path, "--hard", "--yes"];
    assert!(run_bin(tmp.path(), &restore, "").status.success());
    assert_eq!(tea_place(tmp.path()), (Some(1000.0), None));
    let out = edit_place(tmp.path(), "lon", "13.405");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(tea_place(tmp.path()), (Some(1000.0), Some(13.405)));
    let out = edit_place(tmp.path(), "lat", "52.52");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(tea_place(tmp.path()), (Some(52.52), Some(13.405)));
}

#[test]
fn a_dur_starting_past_the_calendar_is_refused_and_nothing_changes() {
    let tmp = tempfile::tempdir().unwrap();
    seed_tea(tmp.path());
    let dur = || -> Option<String> {
        Db::open(tmp.path().join("e.db").to_str().unwrap())
            .unwrap()
            .conn()
            .query_row("SELECT dur FROM entries WHERE field = 'tea'", [], |r| {
                r.get(0)
            })
            .unwrap()
    };
    let edit = |d: &str| edit_tea(tmp.path(), &format!("s|\"dur\": [^,]*|\"dur\": \"{d}\"|"));

    let out = edit("P10000D");
    assert!(out.status.success(), "{out:?}");
    let was = dur();
    assert!(was.is_some());

    let out = edit("P5000000D");
    assert!(!out.status.success(), "{out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("outside the calendar"), "{stderr}");
    assert_eq!(dur(), was);
}

/// da_fuwr1us4: a time edited to past the field's finish is refused as a
/// new entry there is, and the entry stays as it was.
#[test]
fn a_time_past_the_finish_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let utc = seed_tea(tmp.path());
    let finish = ["finish", "tea", "-t", "2026-06-02T12:00", "-z"];
    let out = run_bin(tmp.path(), &[&finish[..], &["Europe/Berlin"]].concat(), "");
    assert!(out.status.success(), "{out:?}");
    let tea = || {
        let db = Db::open(tmp.path().join("e.db").to_str().unwrap()).unwrap();
        let sql = "SELECT at FROM entries WHERE field = 'tea' AND state IS NULL";
        let at: String = db.conn().query_row(sql, [], |r| r.get(0)).unwrap();
        at
    };
    let hid = {
        let db = Db::open(tmp.path().join("e.db").to_str().unwrap()).unwrap();
        let rows = db.entries_for_field("tea", None).unwrap();
        rows.iter().find(|e| e.state.is_none()).unwrap().hid.clone()
    };
    let edit = |hour: &str| {
        let sed = format!("s|2026-06-02T08:00|2026-06-02T{hour}:00|");
        edit_with(tmp.path(), &hid, &sed)
    };
    let out = edit("11");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && said.contains("FINISHED"),
        "{out:?}"
    );
    assert_eq!(tea(), utc);
    assert!(edit("09").status.success());
    assert_ne!(tea(), utc);
}
