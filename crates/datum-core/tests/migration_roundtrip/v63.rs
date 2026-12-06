use super::*;

/// da-ulu8f: v63 lays down `spec_alias_names`, filled from the specs the
/// file already holds and kept by its triggers; v62 takes them away.
#[test]
fn roundtrip_v62_to_v63_spec_alias_names() {
    let db = fresh_at(62);
    let mut spec =
        datum_core::field_spec::FieldSpec::new("mood", datum_core::action::Action::Switch);
    spec.allowed_states = Some(vec!["calm".into()]);
    // The list a spec stored then (da-oklbf retired it), written as it was.
    let listed = |db: &Db, field: &str, names: &[&str]| {
        let list: Vec<_> = (names.iter())
            .map(|n| serde_json::json!({"state": n, "expands_to": format!("x {n}")}))
            .collect();
        db.conn()
            .execute(
                "UPDATE entries SET data = json_set(data, '$.derived_aliases', json(?1))
                  WHERE slug = 'spec:' || ?2",
                rusqlite::params![serde_json::Value::from(list).to_string(), field],
            )
            .unwrap();
    };
    with_live_client_column(db.conn(), || db.save_field_spec(&spec).unwrap());
    listed(&db, "mood", &["mood", "moode", "calm"]);
    let conn = db.conn();
    apply_one_up(conn, 62);
    let names = || -> Vec<String> {
        let mut stmt = conn
            .prepare("SELECT name FROM spec_alias_names ORDER BY name")
            .unwrap();
        let rows = stmt.query_map([], |r| r.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    };
    assert_eq!(names(), ["calm", "mood", "moode"], "filled from the specs");
    let tea = datum_core::field_spec::FieldSpec::new("tea", datum_core::action::Action::Occur);
    with_live_client_column(conn, || db.save_field_spec(&tea).unwrap());
    listed(&db, "tea", &["tea"]);
    assert!(names().contains(&"tea".to_string()), "kept by the triggers");
    apply_one_down(conn, 63);
    assert!(!table_exists(conn, "spec_alias_names"));
    with_live_client_column(conn, || db.save_field_spec(&spec).unwrap());
}
