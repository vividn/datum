use super::*;

/// da-oklbf: v84 drops `spec_alias_names` and lays `spec_states`, filled
/// from the states the specs list, and marks the file for its open to drop
/// the stored lists; v83 takes `spec_states` away and lays
/// `spec_alias_names` again from what the specs still store.
#[test]
fn roundtrip_v83_to_v84_no_derived_aliases() {
    let db = fresh_at(83);
    let mut spec =
        datum_core::field_spec::FieldSpec::new("mood", datum_core::action::Action::Switch);
    spec.allowed_states = Some(vec!["calm".into(), "sad".into()]);
    with_live_client_column(db.conn(), || db.save_field_spec(&spec).unwrap());
    let conn = db.conn();
    let names = |table: &str| -> Vec<String> {
        let mut stmt = conn
            .prepare(&format!("SELECT name FROM {table} ORDER BY name"))
            .unwrap();
        let rows = stmt.query_map([], |r| r.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    };
    let marked = || {
        conn.query_row(
            "SELECT COUNT(*) FROM _meta WHERE key = 'derived_aliases'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    apply_one_up(conn, 83);
    assert!(!table_exists(conn, "spec_alias_names"));
    assert_eq!(
        names("spec_states"),
        ["calm", "sad"],
        "filled from the specs"
    );
    assert_eq!(marked(), 1);
    apply_one_down(conn, 84);
    assert!(!table_exists(conn, "spec_states"));
    assert!(table_exists(conn, "spec_alias_names"));
    assert_eq!(marked(), 0);
}
