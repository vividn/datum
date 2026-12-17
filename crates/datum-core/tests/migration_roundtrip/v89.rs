use super::*;

/// da_9p5pq5yl: v89 is a sync floor alone (sessions, docs/sync-vault.md
/// §4.2): both ways it changes no object of the schema.
#[test]
fn roundtrip_v88_to_v89_sessions_floor() {
    let db = fresh_at(88);
    let conn = db.conn();
    let schema = |conn: &Connection| -> Vec<String> {
        conn.prepare("SELECT ifnull(sql, name) FROM sqlite_master ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    let before = schema(conn);
    (step(88).apply)(conn).unwrap();
    assert_eq!(schema(conn), before);
    (step(88).down)(conn).unwrap();
    assert_eq!(schema(conn), before);
}
