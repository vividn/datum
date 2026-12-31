//! `datum finish F` (da-udkd3): a FINISHED row, terminal. A new entry dated
//! after it is refused, one before it or with no time is written, and the
//! field is hidden as an ignored one is.

use crate::common;

use common::run_cli;
use datum_commands::commands::fields::compute_fields;
use datum_core::db::Db;
use datum_core::shape::FINISHED_STATE_VALUE;
use datum_core::test_util::fresh_db;
use datum_parse::time::now_timestamp;
use serde_json::json;

/// The hid of `field`'s FINISHED row.
fn finish_hid(db: &Db, field: &str) -> String {
    let rows = db.entries_for_field(field, None).unwrap();
    let row = rows
        .iter()
        .find(|e| e.state == Some(json!(FINISHED_STATE_VALUE)))
        .expect("a FINISHED row");
    row.hid.to_string()
}

/// `fields --json`'s row for `field`.
fn listing_of(db: &Db, field: &str) -> serde_json::Value {
    let listing = compute_fields(db).unwrap();
    let row = listing
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["field"] == field);
    row.expect("a row").clone()
}

fn finished_db() -> Db {
    let db = fresh_db();
    run_cli(&["moment", "exp", "-yy", "-t", "10:00"], &db).unwrap();
    run_cli(&["finish", "exp", "-y", "-t", "10:00"], &db).unwrap();
    db
}

#[test]
fn an_entry_after_a_finish_is_refused_saying_how_to_undo_it() {
    let db = finished_db();
    let hid = finish_hid(&db, "exp");
    let err = run_cli(&["moment", "exp", "-y", "-t", "11:00"], &db).unwrap_err();
    let said = format!("{err:#}");
    assert!(said.contains("FINISHED") && said.contains(&hid), "{said}");
    assert!(said.contains(&format!("datum del {hid}")), "{said}");
    // `ignore` is refused; `track` and a second `finish` write nothing.
    run_cli(&["ignore", "exp"], &db).unwrap_err();
    run_cli(&["track", "exp"], &db).unwrap();
    run_cli(&["finish", "exp"], &db).unwrap();
    assert_eq!(db.entries_for_field("exp", None).unwrap().len(), 2);
}

/// da-6iqxu: a field of moments has no off, so its undo is the delete,
/// which leaves no state behind and takes moments again; a field with
/// states, logged or allowed, is told to change the finish's state.
#[test]
fn the_undo_said_is_the_one_that_fits_the_field() {
    let db = finished_db();
    let hid = finish_hid(&db, "exp");
    let advice = |field: &str| {
        let err = run_cli(&["moment", field, "-y", "-t", "11:00"], &db).unwrap_err();
        format!("{err:#}")
    };
    // A remark is a `point` row too, so it gives the field no states.
    run_cli(&["remark", "exp", "a note"], &db).unwrap();
    let said = advice("exp");
    assert!(said.contains(&format!("datum del {hid}")), "{said}");
    run_cli(&["del", &hid], &db).unwrap();
    run_cli(&["moment", "exp", "-y", "-t", "11:00"], &db).unwrap();
    assert_eq!(listing_of(&db, "exp")["states"], json!([]));

    run_cli(&["start", "work", "-yy", "-t", "10:00"], &db).unwrap();
    run_cli(&["finish", "work", "-y", "-t", "10:00"], &db).unwrap();
    let work = finish_hid(&db, "work");
    let said = advice("work");
    assert!(
        said.contains(&format!("datum update {work} state=false")),
        "{said}"
    );

    run_cli(&["setup", "mood", "--add-state", "calm"], &db).unwrap();
    run_cli(&["moment", "mood", "-yy", "-t", "10:00"], &db).unwrap();
    run_cli(&["finish", "mood", "-y", "-t", "10:00"], &db).unwrap();
    let mood = finish_hid(&db, "mood");
    let said = advice("mood");
    assert!(
        said.contains(&format!("datum update {mood} state=false")),
        "{said}"
    );
}

#[test]
fn before_it_untimed_and_the_spec_are_written() {
    let db = finished_db();
    run_cli(&["moment", "exp", "-yy", "-t", "12:00"], &db).unwrap();
    run_cli(&["remark", "exp", "a note"], &db).unwrap();
    run_cli(&["setup", "exp", "--color", "#123456"], &db).unwrap();
    assert_eq!(db.entries_for_field("exp", None).unwrap().len(), 4);
    assert_eq!(
        db.load_spec("exp").unwrap().unwrap().color.as_deref(),
        Some("#123456")
    );
}

/// da-i4dq9: a meta note's `at` only names it, so it is a note with no
/// time: written after a finish, and no finding of `check`'s.
#[test]
fn a_meta_note_is_written_after_a_finish() {
    let db = finished_db();
    run_cli(&["meta", "exp", "a note"], &db).unwrap();
    assert_eq!(db.entries_for_field("exp", None).unwrap().len(), 3);
    assert_eq!(db.after_finished(None).unwrap().1, []);
    assert_eq!(listing_of(&db, "exp")["finished"], json!(true));
}

#[test]
fn the_finish_edited_to_off_takes_entries_again() {
    let db = finished_db();
    let hid = finish_hid(&db, "exp");
    run_cli(&["update", &hid, "state=false"], &db).unwrap();
    run_cli(&["moment", "exp", "-y", "-t", "11:00"], &db).unwrap();
}

#[test]
fn a_finished_field_is_hidden_as_an_ignored_one() {
    let db = finished_db();
    run_cli(&["moment", "kept", "-y", "-t", "10:00"], &db).unwrap();
    run_cli(&["ignore", "kept"], &db).unwrap();
    run_cli(&["moment", "on", "-y", "-t", "10:00"], &db).unwrap();
    // Hidden, both, and only the finished one finished (da-5n7zh), so
    // datum.day can tell it from an ignored one that `track` reopens.
    let flags = |f: &str| {
        let row = listing_of(&db, f);
        (row["ignored"].clone(), row["finished"].clone())
    };
    assert_eq!(
        (flags("exp"), flags("kept"), flags("on")),
        (
            (json!(true), json!(true)),
            (json!(true), json!(false)),
            (json!(false), json!(false))
        )
    );
    // `now` drops it and `now -A` lists it, by the same flag.
    let tracked = db.get_tracked_fields(now_timestamp()).unwrap();
    assert!(tracked.iter().any(|f| f.field == "exp" && f.ignored));
}

#[test]
fn finished_is_a_status_not_a_state() {
    let db = finished_db();
    let err = run_cli(&["setup", "exp", "--add-state", "FINISHED"], &db).unwrap_err();
    assert!(format!("{err:#}").contains("datum finish exp"), "{err:#}");
    run_cli(&["finish", "nothing"], &db).unwrap_err();
    run_cli(&["finish", "timezone"], &db).unwrap_err();
}

/// Of two FINISHED rows the refusal names the first, the one to undo: a
/// bare column beside SQLite's `MIN()` is the minimum's row.
#[test]
fn the_refusal_names_the_first_finish() {
    let db = finished_db();
    let later = finish_hid(&db, "exp");
    run_cli(&["finish", "exp", "-yy", "-t", "11:00"], &db).unwrap();
    let first = db
        .entries_for_field("exp", None)
        .unwrap()
        .into_iter()
        .find(|e| e.state == Some(json!(FINISHED_STATE_VALUE)) && e.hid != later)
        .unwrap()
        .hid
        .to_string();
    let err = run_cli(&["moment", "exp", "-y", "-t", "11:00"], &db).unwrap_err();
    assert!(format!("{err:#}").contains(&first), "{err:#}");
}

/// da_8fg82ovh: the FINISH row carries data as a log does, `KEY=VALUE` and
/// `-k` slots, an alias's too; a list gets it on each row.
#[test]
fn a_finish_carries_data() {
    let db = fresh_db();
    for f in ["a", "b", "c", "d"] {
        run_cli(&["moment", f, "-y"], &db).unwrap();
    }
    let data = |field: &str| {
        let rows = db.entries_for_field(field, None).unwrap();
        let row = rows
            .iter()
            .find(|e| e.state == Some(json!(FINISHED_STATE_VALUE)))
            .expect("a FINISHED row");
        row.data.clone()
    };
    run_cli(&["finish", "a", "comment=merged"], &db).unwrap();
    assert_eq!(data("a"), Some(json!({"comment": ["merged"]})));

    run_cli(&["alias", "set", "idone", "finish b -k comment"], &db).unwrap();
    run_cli(&["idone", "merged"], &db).unwrap();
    assert_eq!(data("b"), Some(json!({"comment": ["merged"]})));

    run_cli(&["finish", "c,d", "-k", "why=done"], &db).unwrap();
    assert_eq!(data("c"), Some(json!({"why": "done"})));
    assert_eq!(data("d"), Some(json!({"why": "done"})));

    // The row's state and time are the finish's own.
    let db = fresh_db();
    run_cli(&["moment", "e", "-y"], &db).unwrap();
    let err = run_cli(&["finish", "e", "state=x"], &db).unwrap_err();
    assert!(format!("{err:#}").contains("state="), "{err:#}");
    assert_eq!(db.entries_for_field("e", None).unwrap().len(), 1);
}

/// da_ozl2v3x6: `-F K` names the field as a log's does, `<field>__<K's
/// value>`, so an alias finishes the field its argument names; the value
/// names the field and is no data, and an unknown field is still refused.
#[test]
fn a_finish_takes_a_field_key() {
    let db = fresh_db();
    run_cli(&["moment", "issue__x", "-y"], &db).unwrap();
    run_cli(
        &[
            "alias",
            "set",
            "idone",
            "finish issue -F issue_id -k comment=",
        ],
        &db,
    )
    .unwrap();
    run_cli(&["idone", "x", "merged"], &db).unwrap();
    let rows = db.entries_for_field("issue__x", None).unwrap();
    let row = rows
        .iter()
        .find(|e| e.state == Some(json!(FINISHED_STATE_VALUE)))
        .expect("a FINISHED row");
    assert_eq!(row.data, Some(json!({"comment": ["merged"]})));

    let err = run_cli(&["idone", "y"], &db).unwrap_err();
    assert!(format!("{err:#}").contains("issue__y"), "{err:#}");
}

/// da_b8ct5cp6: the engine closes an issue as `idone -- <id> <why>`. A `--`
/// before the alias's `-F` value is read as a log reads it, and the reason
/// is the comment's one element as typed, a glued comma too, from any
/// state (a comment is always a list, da-ult68); under `-k comment=` it may
/// be left out.
#[test]
fn a_finish_through_an_alias_takes_a_double_dash() {
    for alias in [
        "finish issue -F issue_id -k comment",
        "finish issue -F issue_id -k comment=",
    ] {
        let db = fresh_db();
        run_cli(&["alias", "set", "idone", alias], &db).unwrap();
        let comment = |id: &str| {
            let rows = db.entries_for_field(&format!("issue__{id}"), None).unwrap();
            let row = rows
                .iter()
                .find(|e| e.state == Some(json!(FINISHED_STATE_VALUE)))
                .expect("a FINISHED row");
            row.data.as_ref().and_then(|d| d.get("comment")).cloned()
        };
        let cases: [(&str, &str, &[&str]); 4] = [
            ("a", "in_review", &["merged"]),
            ("b", "in_review", &[]),
            ("c", "on_staging", &["Promoted to main at 25fdc43f4"]),
            ("e", "in_review", &["a flake at 0,0 then 1,5"]),
        ];
        for (id, state, why) in cases {
            if why.is_empty() && !alias.ends_with('=') {
                continue;
            }
            let field = format!("issue__{id}");
            run_cli(&["switch", &field, state, "-y"], &db).unwrap();
            let mut argv = vec!["idone", "--", id];
            argv.extend_from_slice(why);
            run_cli(&argv, &db).unwrap_or_else(|e| panic!("{alias}: {argv:?}: {e:#}"));
            let want = (!why.is_empty()).then(|| why.join(" "));
            assert_eq!(comment(id), want.map(|w| json!([w])), "{alias}: {argv:?}");
        }
    }
}

/// da_fuwr1us4: an entry moved past its field's finish is refused as a new
/// one there is, and left as it was; one that stays before it is moved.
#[test]
fn a_move_past_the_finish_is_refused() {
    let db = fresh_db();
    run_cli(&["start", "exp", "-yy", "-t", "8:00"], &db).unwrap();
    run_cli(&["finish", "exp", "-yy", "-t", "10:00"], &db).unwrap();
    let finish = finish_hid(&db, "exp");
    let rows = db.entries_for_field("exp", None).unwrap();
    let hid = rows.iter().find(|e| e.hid != finish).unwrap().hid.clone();
    let at = || db.get_entry(&hid).unwrap().at.unwrap().utc();
    let refused = |argv: &[&str]| {
        let was = at();
        let said = format!("{:#}", run_cli(argv, &db).unwrap_err());
        assert!(
            said.contains(&format!("datum update {finish} state=false")),
            "{argv:?}: {said}"
        );
        assert_eq!(at(), was, "{argv:?}");
    };
    let moved = |argv: &[&str]| {
        let was = at();
        run_cli(argv, &db).unwrap();
        assert_ne!(at(), was, "{argv:?}");
    };
    refused(&["retime", &hid, "11:00"]);
    refused(&["retime", &hid, "--offset", "PT3H"]);
    moved(&["retime", &hid, "9:00"]);
    let day = rows[0].at.as_ref().unwrap().civil().date();
    refused(&["update", &hid, &format!("at={day}T11:00")]);
    moved(&["update", &hid, &format!("at={day}T09:30")]);

    // The finish moves freely, alone or with its field.
    run_cli(&["retime", &finish, "12:00"], &db).unwrap();
    moved(&["retime", &hid, "11:30"]);
    moved(&["retime", "--field", "exp", "--offset", "PT1H"]);

    // A revert to a time past where the finish is now is a move too.
    run_cli(&["retime", &hid, "9:00"], &db).unwrap();
    run_cli(&["retime", &finish, "10:00"], &db).unwrap();
    refused(&["revert", &hid]);
}

/// An entry already past the finish, as a sync brings one, takes a change
/// that moves nothing, and a move to before it.
#[test]
fn an_entry_already_past_the_finish_is_edited_and_moved_back() {
    let db = fresh_db();
    run_cli(&["start", "exp", "-yy", "-t", "11:00"], &db).unwrap();
    let hid = db.entries_for_field("exp", None).unwrap()[0].hid.clone();
    run_cli(&["finish", "exp", "-yy", "-t", "10:00"], &db).unwrap();
    run_cli(&["update", &hid, "why=late"], &db).unwrap();
    run_cli(&["retime", &hid, "11:30"], &db).unwrap_err();
    run_cli(&["retime", &hid, "9:00"], &db).unwrap();
    assert_eq!(db.after_finished(None).unwrap().1, []);
}

/// da_fuwr1us4: an entry of another field, or a deleted one, is refused a
/// place past the finish too, and stays as it was.
#[test]
fn an_entry_renamed_or_undeleted_past_the_finish_is_refused() {
    let db = fresh_db();
    for (field, time) in [("exp", "11:00"), ("other", "12:00")] {
        run_cli(&["start", field, "-yy", "-t", time], &db).unwrap();
    }
    let hid = |f: &str| db.entries_for_field(f, None).unwrap()[0].hid.clone();
    let (gone, other) = (hid("exp"), hid("other"));
    run_cli(&["start", "exp", "-yy", "-t", "8:00"], &db).unwrap();
    run_cli(&["del", &gone], &db).unwrap();
    run_cli(&["finish", "exp", "-yy", "-t", "10:00"], &db).unwrap();
    for argv in [&["update", &other, "field=exp"][..], &["revert", &gone]] {
        let said = format!("{:#}", run_cli(argv, &db).unwrap_err());
        assert!(said.contains("'exp' is FINISHED"), "{argv:?}: {said}");
    }
    assert_eq!(hid("other"), other);
    assert_eq!(db.entries_for_field("exp", None).unwrap().len(), 2);
}
