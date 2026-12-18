use super::*;

/// da_lgraujlz: v90 gives `sync_peers` a `version_at`, the rows before NULL;
/// v89 takes it away and keeps the rows.
#[test]
fn roundtrip_v89_to_v90_peer_version_at() {
    let db = fresh_at(89);
    let conn = db.conn();
    assert!(!column_exists(conn, "sync_peers", "version_at"));
    conn.execute(
        "INSERT INTO sync_peers (endpoint_id, label, addrs, added_at, schema)
         VALUES ('e', 'phone', '{}', '2026-12-18T00:00:00Z', 89)",
        [],
    )
    .unwrap();
    apply_one_up(conn, 89);
    let at: Option<String> = conn
        .query_row(
            "SELECT version_at FROM sync_peers WHERE endpoint_id = 'e'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(at, None, "a row before says no time");
    apply_one_down(conn, 90);
    assert!(!column_exists(conn, "sync_peers", "version_at"));
    let schema: u32 = conn
        .query_row(
            "SELECT schema FROM sync_peers WHERE endpoint_id = 'e'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(schema, 89);
}
