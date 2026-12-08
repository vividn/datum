use super::*;

/// da-nfzam: v87 lays `sync_forks`, the second ops one endpoint signed at a
/// seq held; v86 takes it away.
#[test]
fn roundtrip_v86_to_v87_sync_forks() {
    let db = Db::open_in_memory().unwrap();
    let conn = db.conn();
    apply_migrations_down(conn, MIGRATIONS, CURRENT_SCHEMA_VERSION, 86).unwrap();
    assert!(!table_exists(conn, "sync_forks"));
    apply_one_up(conn, 86);
    assert!(table_exists(conn, "sync_forks"));
    apply_one_down(conn, 87);
    assert!(!table_exists(conn, "sync_forks"));
}
