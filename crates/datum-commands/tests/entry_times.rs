//! What an entry's three times say (da_e1mj03mz): `at` is when it happened, as
//! the time flags name it; `create_time` is when it was logged, whatever they
//! name; `modify_time` is when it was last written.

use chrono::{DateTime, Utc};
use datum_commands::cmd::dispatch_argv;
use datum_core::db::Db;
use datum_core::entry::Entry;
use datum_core::test_util::{advance_time, freeze_system_time, freeze_time, fresh_db};
use datum_parse::time::chrono_compat::timestamp;
use datum_parse::time::{system_now, utc_now};

const NOW: &str = "2026-03-10T12:00:00Z";

fn t(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

fn run(db: &Db, line: &str) {
    let argv = format!("datum {line}");
    dispatch_argv(argv.split(' ').map(Into::into).collect(), db)
        .unwrap_or_else(|e| panic!("{line}: {e:#}"));
}

fn logged(line: &str) -> Entry {
    let db = fresh_db();
    run(&db, line);
    let field = line.split(' ').nth(1).unwrap();
    let mut rows = db.entries_for_field(field, None).unwrap();
    assert_eq!(rows.len(), 1, "{line}");
    rows.remove(0)
}

#[test]
fn the_time_flags_move_at_and_never_the_create_time() {
    let _g = freeze_time(NOW);
    for (flags, at) in [
        ("", NOW),
        (" -t -30m", "2026-03-10T11:30:00Z"),
        (" -y -t 10:00", "2026-03-09T10:00:00Z"),
        (" -yy -t 10:00", "2026-03-08T10:00:00Z"),
        (" -d 2026-02-01 -t 10:00", "2026-02-01T10:00:00Z"),
        (" -d 2026-04-01 -t 10:00", "2026-04-01T10:00:00Z"),
    ] {
        let e = logged(&format!("moment coffee -z UTC{flags}"));
        assert_eq!(e.at.unwrap().utc(), t(at), "at of{flags}");
        assert_eq!(e.create_time, timestamp(t(NOW)), "create_time of{flags}");
        assert_eq!(e.modify_time, timestamp(t(NOW)), "modify_time of{flags}");
    }
}

#[test]
fn a_period_a_day_and_a_record_are_created_now_too() {
    let _g = freeze_time(NOW);
    let period = logged("on nap 30m -z UTC -y -t 10:00");
    assert_eq!(period.at.as_ref().unwrap().utc(), t("2026-03-09T10:00:00Z"));
    let day = logged("moment trip -z UTC -y");
    assert!(day.at.as_ref().unwrap().utc() < t("2026-03-10T00:00:01Z"));
    let record = logged("record book emma");
    assert!(record.at.is_none());
    for e in [period, day, record] {
        assert_eq!(
            (e.create_time, e.modify_time),
            (timestamp(t(NOW)), timestamp(t(NOW))),
            "{}",
            e.field
        );
    }
}

#[test]
fn an_update_and_a_delete_move_the_modify_time_alone() {
    let _g = freeze_time(NOW);
    let db = fresh_db();
    run(&db, "moment coffee -z UTC -y -t 10:00");
    let hid = db.entries_for_field("coffee", None).unwrap()[0].hid.clone();
    let times = || {
        let time = |column: &str| -> Option<DateTime<Utc>> {
            let sql = format!("SELECT {column} FROM entries WHERE hid = ?1");
            let read = |r: &rusqlite::Row| r.get::<_, Option<String>>(0);
            db.conn()
                .query_row(&sql, [hid.as_str()], read)
                .unwrap()
                .map(|s| t(&s))
        };
        ["at", "create_time", "modify_time", "deleted_at"].map(time)
    };
    let (at, now) = (Some(t("2026-03-09T10:00:00Z")), Some(t(NOW)));
    assert_eq!(times(), [at, now, now, None]);

    advance_time("1h");
    run(&db, &format!("update {hid} cups=2"));
    let later = Some(t("2026-03-10T13:00:00Z"));
    assert_eq!(times(), [at, now, later, None]);

    advance_time("1h");
    run(&db, &format!("delete {hid}"));
    let last = Some(t("2026-03-10T14:00:00Z"));
    assert_eq!(times(), [at, now, last, last]);
}

/// `script --now 2099` freezes the person's time in production: an op signed
/// under it says the machine's, or every other copy would hold it till 2099.
#[test]
fn an_ops_clock_is_the_machines_under_a_frozen_now() {
    let _g = freeze_time("2099-01-01T00:00:00Z");
    let _s = freeze_system_time(NOW);
    assert_eq!(
        (utc_now(), system_now()),
        (t("2099-01-01T00:00:00Z"), t(NOW))
    );
    let db = fresh_db();
    run(&db, "moment coffee");
    let e = db.entries_for_field("coffee", None).unwrap().remove(0);
    assert_eq!(e.create_time, timestamp(t("2099-01-01T00:00:00Z")));
    let hlc: String = db
        .conn()
        .query_row("SELECT MAX(hlc) FROM ops", [], |r| r.get(0))
        .unwrap();
    assert!(hlc.starts_with("2026-03-10T12:00:00.000Z/"), "{hlc}");
}
