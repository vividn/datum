//! `datum states <field>` — the states a field declares, then every state
//! it has been logged with that the spec does not declare, each with how
//! many entries carry it and when it was last used, an archived one marked
//! (da-7905t).
//!
//! Tidying a field («did I type `mood happy` and `mood Happy`?») and
//! checking a field for drift are both this one read.

use anyhow::Result;
use datum_core::action::Action;
use datum_core::db::Db;
use datum_core::shape::is_status_state;
use datum_core::time::{parse_utc, ymd_hm, Zone};
use datum_core::visible::visible;
use datum_parse::time::TimestampExt;
use jiff::Timestamp;
use serde_json::{json, Value as JsonValue};

use crate::args::{ShowFlag, StatesArgs};
use crate::render::colors::{state_rgb, structured_state_rgb};
use crate::render::format_grid;
use crate::render::state_truncate::state_label;

pub fn states(args: StatesArgs, db: &Db) -> Result<()> {
    let listings = (args.fields.iter())
        .map(|f| compute_states(db, f))
        .collect::<Result<Vec<_>>>()?;
    match (args.show, listings.as_slice()) {
        (ShowFlag::None, _) => {}
        (ShowFlag::Json, [one]) => println!("{}", serde_json::to_string_pretty(one)?),
        (ShowFlag::Json, many) => println!("{}", serde_json::to_string_pretty(many)?),
        (_, listings) => {
            for (field, listing) in args.fields.iter().zip(listings) {
                if listings.len() > 1 {
                    println!("{field}");
                }
                let start = db
                    .load_spec(field)?
                    .is_some_and(|s| s.verb == Action::Start);
                print!("{}", visible(&format_states(listing, start)));
            }
        }
    }
    Ok(())
}

/// `{"field", "states": [{"state", "declared", "archived", "count",
/// "last_used", "color", "description"}]}`: the declared states in the spec's
/// order, then the undeclared ones most used first. `archived` is the spec's
/// [`archived_states`](datum_core::field_spec::FieldSpec::archived_states),
/// and a multi-state holding one. `last_used` is the latest
/// `at` (RFC 3339, UTC), null when never used or used only timeless;
/// `color` is the resolved colour the CLI paints the state with.
pub fn compute_states(db: &Db, field: &str) -> Result<JsonValue> {
    let spec = db.load_spec(field)?;
    let mut used: Vec<_> = db
        .field_state_uses(field)?
        .into_iter()
        // TRACKED and IGNORED are statuses, not states (da-5ifp).
        .filter(|(s, ..)| !is_status_state(s))
        .collect();
    if spec.is_none() && used.is_empty() {
        anyhow::bail!("states: no field '{field}': nothing logged and no spec");
    }
    let name = |s: &JsonValue| s.as_str().map_or_else(|| s.to_string(), str::to_string);
    let archived: Vec<&String> = spec.iter().flat_map(|s| s.archived_states()).collect();
    let is_archived = |s: &JsonValue| archived.contains(&&name(s));
    let row = |state: JsonValue, declared: bool, use_: Option<(usize, Option<_>)>| {
        let (count, last) = use_.unwrap_or_default();
        let text = name(&state);
        let archived = state
            .as_array()
            .map_or_else(|| is_archived(&state), |a| a.iter().any(is_archived));
        json!({
            "state": state,
            "declared": declared,
            "archived": archived,
            "count": count,
            "last_used": last.map(|t: Timestamp| t.to_rfc3339()),
            // A multi-state's color is each of its states', none of its own (da-dz32d);
            // an object's its id's, as the tail paints it (da-65mbu).
            "color": match &state {
                JsonValue::Array(_) => None,
                JsonValue::Object(o) => Some(structured_state_rgb(o, spec.as_ref()).hex()),
                _ => Some(state_rgb(&text, spec.as_ref()).hex()),
            },
            "description": spec.as_ref().and_then(|s| s.state_descriptions.get(&text)),
        })
    };
    let mut rows = Vec::new();
    for state in spec.iter().flat_map(|s| s.declared_states()) {
        let found = used.iter().position(|(s, ..)| name(s) == *state);
        let use_ = found.map(|i| used.remove(i)).map(|(_, n, last)| (n, last));
        rows.push(row(json!(state), true, use_));
    }
    for (state, n, last) in used {
        rows.push(row(state, false, Some((n, last))));
    }
    Ok(json!({ "field": field, "states": rows }))
}

/// The table: `state  entries  last used  color  description`, an archived
/// or undeclared state saying so where a declared one has its description.
/// `start`: the field's verb is start, whose `true` / `false` are its own.
pub fn format_states(listing: &JsonValue, start: bool) -> String {
    let rows: Vec<Vec<String>> = listing["states"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let last = match (r["count"].as_u64(), r["last_used"].as_str()) {
                (Some(0), _) => "never".to_string(),
                (_, None) => "timeless".to_string(),
                (_, Some(t)) => parse_utc(t)
                    .map_or_else(|_| t.to_string(), |t| ymd_hm(Zone::host().local_naive(t))),
            };
            let state = &r["state"];
            // A `true` / `false` reads `on` / `off`, as in `tail`, and is
            // never undeclared: a start/stop field's are the verb's own, a
            // switch field's what switching it on or off stores (da-tpktb).
            let description = match (&r["declared"], state) {
                _ if r["archived"] == true => r["description"]
                    .as_str()
                    .map_or_else(|| "archived".to_string(), |d| format!("archived — {d}")),
                (JsonValue::Bool(true), _) => r["description"].as_str().unwrap_or("").to_string(),
                (_, JsonValue::Bool(_)) if start => "the on/off kind's own".to_string(),
                (_, JsonValue::Bool(true)) => "the field switched on".to_string(),
                (_, JsonValue::Bool(false)) => "the field switched off".to_string(),
                _ => "undeclared".to_string(),
            };
            // A multi-state reads `good,bad`, as in `tail`.
            let label = match state {
                JsonValue::Array(states) => {
                    states.iter().map(state_label).collect::<Vec<_>>().join(",")
                }
                state => state_label(state),
            };
            vec![
                label,
                r["count"].to_string(),
                last,
                r["color"].as_str().unwrap_or("").to_string(),
                description,
            ]
        })
        .collect();
    use crate::render::term_layout::Give::{Field, Text, Whole};
    format_grid(
        &["state", "entries", "last used", "color", "description"],
        &[Field, Whole, Whole, Whole, Text],
        &rows,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use datum_core::action::Action;
    use datum_core::entry::Verb;
    use datum_core::field_spec::FieldSpec;
    use datum_core::test_util::{entry_builder, fresh_db};
    use datum_core::time::chrono_compat::timestamp;

    /// A last use before year 0 is shown as it is stored, `-0044`.
    #[test]
    fn a_last_use_before_year_0_says_its_day_as_stored() {
        let listing = json!({ "states": [
            { "state": "on", "count": 1, "last_used": "-0044-03-15T12:00:00Z" },
        ] });
        let text = format_states(&listing, false);
        assert!(text.contains(" -0044-03-15 "), "{text}");
    }

    /// A declared switch field with an undeclared state typed into it:
    /// the declared ones first, in the spec's order, unused ones honestly
    /// at 0 and never; then the undeclared one, marked.
    #[test]
    fn declared_then_undeclared_with_counts_and_last_use() {
        let db = fresh_db();
        let mut spec = FieldSpec::new("mood", Action::Switch);
        spec.allowed_states = Some(vec!["sad".into(), "happy".into(), "calm".into()]);
        spec.state_descriptions
            .insert("happy".into(), "joyful".into());
        spec.state_colors.insert("happy".into(), "#00ff00".into());
        db.save_field_spec(&spec).unwrap();
        let t = |h| chrono::DateTime::parse_from_rfc3339(h).unwrap().to_utc();
        for (state, at) in [
            ("happy", "2026-10-01T09:00:00Z"),
            ("Happy", "2026-10-02T09:00:00Z"),
            ("happy", "2026-10-03T09:00:00Z"),
            ("sad", "2026-10-04T09:00:00Z"),
        ] {
            entry_builder("mood")
                .verb(Verb::Switch)
                .state(json!(state))
                .time_start_utc(timestamp(t(at)))
                .insert(&db);
        }

        let listing = compute_states(&db, "mood").unwrap();
        let rows: Vec<(&str, bool, u64, Option<&str>)> = listing["states"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["state"].as_str().unwrap(),
                    r["declared"].as_bool().unwrap(),
                    r["count"].as_u64().unwrap(),
                    r["last_used"].as_str(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("sad", true, 1, Some("2026-10-04T09:00:00+00:00")),
                ("happy", true, 2, Some("2026-10-03T09:00:00+00:00")),
                ("calm", true, 0, None),
                ("Happy", false, 1, Some("2026-10-02T09:00:00+00:00")),
            ]
        );
        assert_eq!(listing["states"][1]["description"], "joyful");
        assert_eq!(listing["states"][1]["color"], "#00ff00");

        let table = format_states(&listing, false);
        let lines: Vec<&str> = table.lines().map(str::trim_end).collect();
        assert!(lines[0].starts_with("state  entries  last used"), "{table}");
        assert!(lines[2].ends_with("#00ff00  joyful"), "{table}");
        assert!(lines[3].contains("  0        never "), "{table}");
        assert!(lines[4].ends_with("undeclared"), "{table}");
        assert_eq!(lines.len(), 5, "{table}");
    }

    /// No declared states: only what was used, each marked undeclared; a
    /// start/stop field's on and off are `true` and `false`.
    #[test]
    fn a_field_without_declared_states_lists_what_was_used() {
        let db = fresh_db();
        for state in [true, false, true] {
            entry_builder("work").state(json!(state)).insert(&db);
        }
        let listing = compute_states(&db, "work").unwrap();
        let states = &listing["states"];
        assert_eq!(states[0]["state"], json!(true));
        assert_eq!(states[0]["count"], 2);
        assert_eq!(states[1]["state"], json!(false));
        assert_eq!(states.as_array().unwrap().len(), 2);
        assert!(states
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["declared"] == false));
    }

    /// The table says a start/stop field's states as `tail` does, `on`
    /// and `off`, the verb's own; the listing keeps `true` / `false`
    /// (da-tpktb).
    #[test]
    fn a_start_stop_field_reads_on_and_off_in_the_table() {
        let db = fresh_db();
        db.save_field_spec(&FieldSpec::new("work", Action::Start))
            .unwrap();
        // `true` twice, so it lists first: most used first.
        for state in [true, false, true] {
            entry_builder("work").state(json!(state)).insert(&db);
        }
        let listing = compute_states(&db, "work").unwrap();
        let states: Vec<_> = listing["states"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| &r["state"])
            .collect();
        assert_eq!(states, [&json!(true), &json!(false)]);
        let table = format_states(&listing, true);
        let lines: Vec<&str> = table.lines().collect();
        for (line, word) in lines[1..].iter().zip(["on", "off"]) {
            assert!(line.starts_with(word), "{table}");
            assert!(line.ends_with("the on/off kind's own"), "{table}");
        }
        assert!(
            !table.contains("true") && !table.contains("undeclared"),
            "{table}"
        );
    }

    /// A switch field's `false` reads `off`, as in `tail`, but it is how any
    /// switch field ends, nothing of the start/stop verb's (da-tpktb).
    #[test]
    fn a_switch_field_ended_with_false_reads_off() {
        let db = fresh_db();
        db.save_field_spec(&FieldSpec::new("reading", Action::Switch))
            .unwrap();
        for state in [json!("Dune"), json!(false)] {
            entry_builder("reading").state(state).insert(&db);
        }
        let listing = compute_states(&db, "reading").unwrap();
        let table = format_states(&listing, false);
        let end = table.lines().find(|l| l.starts_with("off ")).unwrap();
        assert!(end.ends_with("the field switched off"), "{table}");
        assert!(!table.contains("start/stop"), "{table}");
    }

    /// A multi-state is a row of its own beside its states', with its own
    /// last use, which collect's view sorts it by (da-dz32d).
    #[test]
    fn a_multi_state_is_a_row_of_its_own() {
        let db = fresh_db();
        let t = |h| chrono::DateTime::parse_from_rfc3339(h).unwrap().to_utc();
        for (state, at) in [
            (json!("good"), "2026-10-01T09:00:00Z"),
            (json!(["good", "bad"]), "2026-10-02T09:00:00Z"),
        ] {
            entry_builder("mood")
                .verb(Verb::Switch)
                .state(state)
                .time_start_utc(timestamp(t(at)))
                .insert(&db);
        }
        let listing = compute_states(&db, "mood").unwrap();
        let row = |state: JsonValue| {
            let rows = listing["states"].as_array().unwrap();
            let r = rows.iter().find(|r| r["state"] == state).unwrap();
            (r["count"].as_u64().unwrap(), r["last_used"].clone())
        };
        let at = json!("2026-10-02T09:00:00+00:00");
        assert_eq!(row(json!("good")), (2, at.clone()));
        assert_eq!(row(json!("bad")), (1, at.clone()));
        assert_eq!(row(json!(["good", "bad"])), (1, at));
        assert_eq!(listing["states"].as_array().unwrap().len(), 3);
        let table = format_states(&listing, false);
        let multi = table
            .lines()
            .find(|l| l.starts_with("good,bad "))
            .expect(&table);
        assert!(!multi.contains('#') && !table.contains('['), "{table}");
    }

    /// An archived state is marked, and so is a multi-state holding one,
    /// which collect does not offer (da-tqj30).
    #[test]
    fn an_archived_state_is_marked() {
        let db = fresh_db();
        let mut spec = FieldSpec::new("mood", Action::Switch);
        spec.allowed_states = Some(vec!["good".into()]);
        spec.archived = vec!["bad".into(), "meh".into()];
        spec.state_descriptions.insert("meh".into(), "so-so".into());
        db.save_field_spec(&spec).unwrap();
        for state in [json!("good"), json!("bad"), json!(["good", "bad"])] {
            entry_builder("mood")
                .verb(Verb::Switch)
                .state(state)
                .insert(&db);
        }
        let listing = compute_states(&db, "mood").unwrap();
        let rows = listing["states"].as_array().unwrap();
        let archived = |state: JsonValue| {
            let r = rows.iter().find(|r| r["state"] == state).unwrap();
            r["archived"].clone()
        };
        assert_eq!(archived(json!("good")), false);
        assert_eq!(archived(json!("bad")), true);
        assert_eq!(archived(json!("meh")), true);
        assert_eq!(archived(json!(["good", "bad"])), true);
        let table = format_states(&listing, false);
        let line = |start: &str| table.lines().find(|l| l.starts_with(start)).unwrap();
        assert!(line("bad ").trim_end().ends_with(" archived"), "{table}");
        assert!(line("meh ").ends_with("archived — so-so"), "{table}");
        assert!(
            line("good,bad ").trim_end().ends_with(" archived"),
            "{table}"
        );
        assert!(!line("good ").contains("archived"), "{table}");
    }

    /// An object state is colored by its id, as the tail paints it: the
    /// color a plain state of that name has (da-65mbu).
    #[test]
    fn an_object_state_is_colored_by_its_id() {
        let db = fresh_db();
        let state = json!({"id": "hades", "medium": "videogame"});
        entry_builder("game")
            .verb(Verb::Switch)
            .state(state.clone())
            .insert(&db);
        let listing = compute_states(&db, "game").unwrap();
        assert_eq!(listing["states"][0]["state"], state);
        assert_eq!(
            listing["states"][0]["color"],
            state_rgb("hades", None).hex(),
            "{listing}"
        );
    }

    #[test]
    fn an_unknown_field_is_an_error() {
        let db = fresh_db();
        let err = compute_states(&db, "nope").unwrap_err().to_string();
        assert!(err.contains("no field 'nope'"), "{err}");
    }
}
