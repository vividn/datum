use super::*;

/// da-zi3ix: v85 lays `vault_seen`, the names the sync vault has opened or
/// put; v84 takes it away.
#[test]
fn roundtrip_v84_to_v85_vault_seen() {
    let db = Db::open_in_memory().unwrap();
    let conn = db.conn();
    apply_migrations_down(conn, MIGRATIONS, CURRENT_SCHEMA_VERSION, 84).unwrap();
    let tables = || {
        conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'vault_seen'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    assert_eq!(tables(), 0);
    apply_one_up(conn, 84);
    assert_eq!(tables(), 1);
    apply_one_down(conn, 85);
    assert_eq!(tables(), 0);
}
