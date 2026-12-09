use super::*;

/// da-gnaow1t0: v88 derives `modify_time_ms` in integer arithmetic, chrono's
/// `timestamp_millis` whatever the SQLite build, where v87 went through a
/// float (…05.999696599 read as …06.000 under some builds); its index stays
/// whole both ways.
#[test]
fn roundtrip_v87_to_v88_modify_time_ms_int() {
    let db = Db::open_in_memory().unwrap();
    let conn = db.conn();
    conn.execute_batch(
        "CREATE TEMP TABLE t (modify_time TEXT);
         INSERT INTO t VALUES ('2026-06-04T23:50:05.999696599+00:00'),
             ('2026-06-04T23:50:05+00:00'), ('2026-06-04T23:50:05.5Z'),
             ('2026-06-04T23:50:05.12+02:00'), ('1969-12-31T23:59:58.5+00:00');",
    )
    .unwrap();
    let times: Vec<String> = conn
        .prepare("SELECT modify_time FROM t")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let ms = |conn: &Connection, t: &str| -> i64 {
        conn.execute("UPDATE entries SET modify_time = ?1", [t])
            .unwrap();
        conn.query_row("SELECT modify_time_ms FROM entries", [], |r| r.get(0))
            .unwrap()
    };
    conn.execute_batch(
        "INSERT INTO entries (hid, slug, content_hash, field, at, create_time, modify_time, client_id)
         VALUES ('h1', 'f:x', 'c', 'f', '2026-06-04T23:50:05Z', '2026-06-04T23:50:05Z',
                 '2026-06-04T23:50:05Z', 'd');",
    )
    .unwrap();
    let chrono_ms = |t: &str| {
        chrono::DateTime::parse_from_rfc3339(t)
            .unwrap()
            .timestamp_millis()
    };
    for t in &times {
        assert_eq!(ms(conn, t), chrono_ms(t), "{t}");
    }
    let ok = |conn: &Connection| -> String {
        conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .unwrap()
    };
    let ddl = |conn: &Connection| -> String {
        conn.query_row(
            "SELECT sql FROM sqlite_schema WHERE name = 'entries'",
            [],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert!(
        !ddl(conn).contains("'subsec'"),
        "schema.sql lays the integer form"
    );
    apply_migrations_down(conn, MIGRATIONS, CURRENT_SCHEMA_VERSION, 87).unwrap();
    assert!(
        ddl(conn).contains("'subsec'"),
        "the down finds schema.sql's spelling"
    );
    assert_eq!(ok(conn), "ok");
    let t = &times[0];
    let float: i64 = conn
        .query_row(
            "SELECT CAST(unixepoch(?1, 'subsec') * 1000 AS INTEGER)",
            [t],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(ms(conn, t), float, "v87 is the float again");
    apply_one_up(conn, 87);
    assert_eq!(ok(conn), "ok");
    assert!(!ddl(conn).contains("'subsec'"));
    assert_eq!(ms(conn, t), chrono_ms(t));
}
