use super::*;

/// da_yxjrlgek: v91 is a sync floor alone (an account admits a full
/// member, docs/sync-vault.md §1.8): both ways it changes no object of the schema.
#[test]
fn roundtrip_v90_to_v91_account_member_floor() {
    let db = fresh_at(90);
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
    (step(90).apply)(conn).unwrap();
    assert_eq!(schema(conn), before);
    (step(90).down)(conn).unwrap();
    assert_eq!(schema(conn), before);
}
