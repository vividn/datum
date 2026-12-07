use super::*;

/// da-ub1p8: v86 lays `purge_floors`; v85 takes it away, each floor back to
/// a stub row per seq it covers, the settled ones with an HLC, so no seq
/// opens a gap and none settled reads as provisional.
#[test]
fn roundtrip_v85_to_v86_purge_floors() {
    let db = Db::open_in_memory().unwrap();
    let conn = db.conn();
    apply_migrations_down(conn, MIGRATIONS, CURRENT_SCHEMA_VERSION, 85).unwrap();
    let tables = || {
        conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'purge_floors'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    assert_eq!(tables(), 0);
    apply_one_up(conn, 85);
    assert_eq!(tables(), 1);
    conn.execute(
        "INSERT INTO ops (endpoint, seq, hlc, hid, slug, kind, applied, body)
         VALUES ('e', 2, 'h', '~chain', '', 'chain', 1, '{}')",
        [],
    )
    .unwrap();
    conn.execute("INSERT INTO purge_floors VALUES ('e', 4, 1)", [])
        .unwrap();
    apply_one_down(conn, 86);
    assert_eq!(tables(), 0);
    let rows: Vec<(i64, String, i64)> = conn
        .prepare("SELECT seq, hlc, applied FROM ops WHERE endpoint = 'e' ORDER BY seq")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    let want = [(1, "floor", 3), (2, "h", 1), (3, "", 3), (4, "", 3)];
    let want: Vec<_> = want
        .iter()
        .map(|(s, h, a)| (*s, h.to_string(), *a))
        .collect();
    assert_eq!(rows, want);
}
