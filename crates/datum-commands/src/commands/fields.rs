//! `datum fields` — every field the database knows: the ones logged and the
//! ones declared, each with its spec and the states it has been logged with.
//!
//! What a front end needs to offer a field without the user typing it
//! (datum.day's widget bar, da-g8o8): the spec says what a press means
//! where one is declared, and the logged states are the evidence where one
//! is not.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use datum_core::db::Db;
use datum_core::field_spec::{verb_from_log, FieldSpec, PresentationSpec};
use datum_core::shape::{is_finished_state, is_hidden_state, is_status_state};
use datum_core::timezone_field::{state_zone, TIMEZONE_FIELD};
use datum_core::visible::visible;
use datum_parse::time::rfc3339::millis_text;
use datum_parse::time::{now_timestamp, TimestampExt};
use jiff::Timestamp;
use serde_json::{json, Value as JsonValue};

use crate::args::{DbAliasResolver, FieldsArgs, ShowFlag};
use crate::commands::render_helpers::field_positions;
use crate::commands::spec::spec_json;
use crate::render::colors::{field_hex, state_rgb};
use crate::render::format_grid;

pub fn fields(args: FieldsArgs, db: &Db) -> Result<()> {
    let mut listing = if args.fields.is_empty() {
        compute_fields(db)?
    } else {
        compute_named_fields(db, &args.fields)?
    };
    if args.by_frecency {
        by_frecency(&mut listing, &db.field_frecency(now_timestamp())?);
    }
    if args.by_recency {
        by_recency(&mut listing, &db.field_recency(now_timestamp())?);
    }
    if args.show == ShowFlag::None {
        return Ok(());
    }
    if args.show == ShowFlag::Json {
        println!("{}", serde_json::to_string_pretty(&listing)?);
        return Ok(());
    }
    print!(
        "{}",
        visible(&format_listing(&listing, args.include_ignored))
    );
    Ok(())
}

/// `--sort frecency` (da-xtkcp): each row gains its `frecency`
/// ([`Db::field_frecency`]) and the rows go most used first — a stable
/// sort, so equals keep their alphabetical order. The web's fields bar
/// orders each of its rows by it, left to right; it asks only when it
/// re-sorts, so a plain `fields` never pays for the read.
fn by_frecency(listing: &mut JsonValue, frecency: &HashMap<String, f64>) {
    let Some(rows) = listing.as_array_mut() else {
        return;
    };
    for row in rows.iter_mut() {
        let score = row["field"]
            .as_str()
            .and_then(|f| frecency.get(f))
            .copied()
            .unwrap_or(0.0);
        row["frecency"] = json!(score);
    }
    let score = |row: &JsonValue| row["frecency"].as_f64().unwrap_or(0.0);
    rows.sort_by(|a, b| score(b).total_cmp(&score(a)));
}

/// `--sort recency` (da-lw7ue): each row gains its `last_used`
/// ([`Db::field_recency`], null where the field has none) and the rows go
/// most recently used first — stable, so equals and the unused keep their
/// alphabetical order. datum.day's collect widget orders each row by it.
fn by_recency(listing: &mut JsonValue, last: &HashMap<String, Timestamp>) {
    let Some(rows) = listing.as_array_mut() else {
        return;
    };
    let at = |row: &JsonValue| row["field"].as_str().and_then(|f| last.get(f)).copied();
    rows.sort_by_key(|row| std::cmp::Reverse(at(row)));
    for row in rows.iter_mut() {
        row["last_used"] = json!(at(row).map(|t| millis_text(t.timestamp_millis())));
    }
}

/// The plain listing (da-1lnf): a `field` / `states` header over one row
/// per field, so the second column reads as what it is — the set of states
/// the field has been logged with, not its current one.
///
/// Ignored and finished fields are left out unless `include_ignored`, and a
/// footer says how many and that `-A` lists them; when one is shown a third
/// `ignored` column says which, `finished` for a finished one (da-6iqxu).
/// `--json` never comes through here:
/// it carries every field with its `ignored` flag, which is what the web
/// widget bar reads.
pub fn format_listing(listing: &JsonValue, include_ignored: bool) -> String {
    let ignored = |row: &JsonValue| row["ignored"] == json!(true);
    let finished = |row: &JsonValue| row["finished"] == json!(true);
    let (shown, hidden): (Vec<&JsonValue>, Vec<&JsonValue>) = listing
        .as_array()
        .into_iter()
        .flatten()
        .partition(|row| include_ignored || !ignored(row));
    let mark = shown.iter().any(|row| ignored(row));
    let mut headers = vec!["field", "states"];
    if mark {
        headers.push("ignored");
    }
    let rows: Vec<Vec<String>> = shown
        .iter()
        .map(|row| {
            let states: Vec<String> = row["states"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| s.as_str().map_or_else(|| s.to_string(), str::to_string))
                .collect();
            let mut cells = vec![
                row["field"].as_str().unwrap_or("").to_string(),
                states.join(" "),
            ];
            if mark {
                let cell = match (finished(row), ignored(row)) {
                    (true, _) => "finished",
                    (_, true) => "true",
                    _ => "",
                };
                cells.push(cell.to_string());
            }
            cells
        })
        .collect();
    use crate::render::term_layout::Give;
    let give = [Give::Field, Give::Text, Give::Whole];
    let mut out = format_grid(&headers, &give[..headers.len()], &rows);
    if !hidden.is_empty() {
        let done = hidden.iter().filter(|row| finished(row)).count();
        let kinds: Vec<String> = [(done, "finished"), (hidden.len() - done, "ignored")]
            .into_iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, word)| format!("{n} {word}"))
            .collect();
        let them = if hidden.len() == 1 { "it" } else { "them" };
        out.push_str(&format!(
            "hidden: {} (`datum fields -A` lists {them})\n",
            kinds.join(", ")
        ));
    }
    out
}

/// `[{"field", "spec", "states", "color", "state_colors", "symbol", "ignored",
/// "finished", "y", "height"}]`, alphabetical by
/// field. `color` and `state_colors` are the RESOLVED colours (spec override
/// → md5 fallback, ANSI-256 legacy numbers included) that
/// `crates/datum-commands/src/render/colors.rs` paints the CLI with — so a
/// caller like the web widget bar never has to re-derive them (da-yiyj).
/// `state_colors` covers every state the field has been logged with plus
/// every `allowed_states` entry, since a not-yet-logged allowed state still
/// gets a button. `ignored` is the field's latest status hiding it
/// ([`is_hidden_state`]: IGNORED or FINISHED, da-d08c) — whether a spec
/// exists has no say in it — and `finished` whether that status is FINISHED
/// ([`is_finished_state`], da-5n7zh), which no `track` reopens.
/// `y` and `height` are where the field's band sits across the dayview and
/// nowview, 0 at the top and `y` its top edge — resolved as they resolve it
/// (the anchor's place scaled by the ratios for a `relative_to` field,
/// da-btyvj; else spec `y`, else the name's hash, either one the band's
/// centre when no `height` is set, da-1r506), so the web orders its buttons by the pictures
/// (da-vu7pi) and the Placement tab draws every lane without re-deriving it.
pub fn compute_fields(db: &Db) -> Result<JsonValue> {
    let mut by_field: BTreeMap<String, Vec<JsonValue>> = db
        .distinct_fields()?
        .into_iter()
        .map(|f| (f, Vec::new()))
        .collect();
    for (field, state) in db.distinct_field_states()? {
        let entry = by_field.entry(field).or_default();
        if is_a_state(&state) {
            entry.push(state);
        }
    }
    // A meta field's spec (an old `spec:layout`, say) is no life field, and
    // a template's covers fields without being one: a chip for it would
    // mint a new field on every press (da-jguh2).
    for field in db.spec_fields()? {
        by_field.entry(field).or_default();
    }
    listing(db, &by_field)
}

/// [`compute_fields`]' rows for `names` alone, reading only their specs and
/// the anchors theirs name. A name the database knows nothing of is a row
/// too, with no spec or states, its lane where the pictures will draw it —
/// the field Placement places before it is saved (da-gq232).
pub fn compute_named_fields(db: &Db, names: &[String]) -> Result<JsonValue> {
    let mut by_field: BTreeMap<String, Vec<JsonValue>> =
        names.iter().map(|f| (f.clone(), Vec::new())).collect();
    for (field, state) in db.distinct_field_states()? {
        if let Some(entry) = by_field.get_mut(&field).filter(|_| is_a_state(&state)) {
            entry.push(state);
        }
    }
    listing(db, &by_field)
}

/// da-5ifp: TRACKED, IGNORED and FINISHED are statuses, not states a field can be
/// switched to.
fn is_a_state(state: &JsonValue) -> bool {
    !is_status_state(state)
}

/// The names a state is painted by, as the page looks them up (a string as
/// itself, a number as its JSON), each with the name its color is of: a
/// multi-state's members each, as the CLI paints each its own (da-n2oa7), and
/// an object by its label, `{balatro}`, in its id's color (da-65mbu). A
/// boolean or an object with no id names none.
fn paint_names(state: &JsonValue, into: &mut BTreeMap<String, String>) {
    match state {
        JsonValue::String(s) => _ = into.insert(s.clone(), s.clone()),
        JsonValue::Number(n) => _ = into.insert(n.to_string(), n.to_string()),
        JsonValue::Object(o) => {
            if let Some(id) = o.get("id").and_then(JsonValue::as_str) {
                into.insert(format!("{{{id}}}"), id.to_string());
            }
        }
        JsonValue::Array(items) => items.iter().for_each(|v| paint_names(v, into)),
        _ => {}
    }
}

/// One row a field, in `by_field`'s order: each spec read as dayview reads
/// it, a template's applied to the fields it covers (da-yorr2), and each
/// lane with its anchors honoured (da-btyvj).
fn listing(db: &Db, by_field: &BTreeMap<String, Vec<JsonValue>>) -> Result<JsonValue> {
    let names: Vec<&str> = by_field.keys().map(String::as_str).collect();
    let specs = db.load_registry_for(&names)?.fields;
    let positions = field_positions(db, &specs, &names)?;
    let latest = db.batch_state_at(&names, now_timestamp())?;
    Ok(JsonValue::Array(
        by_field
            .iter()
            .map(|(field, states)| {
                let ignored = latest.get(field).is_some_and(is_hidden_state);
                let finished = latest.get(field).is_some_and(is_finished_state);
                let spec = specs.get(field);
                let color = field_hex(field, spec);
                let mut state_names = BTreeMap::new();
                states.iter().for_each(|s| paint_names(s, &mut state_names));
                if let Some(allowed) = spec.and_then(|s| s.allowed_states.as_deref()) {
                    state_names.extend(allowed.iter().map(|s| (s.clone(), s.clone())));
                }
                let state_colors: JsonValue = state_names
                    .into_iter()
                    .map(|(s, of)| {
                        // `true` names on, which is painted in the field's color (da-qryu8).
                        let hex = if s == "true" {
                            color.clone()
                        } else {
                            state_rgb(&of, spec).hex()
                        };
                        (s, json!(hex))
                    })
                    .collect::<serde_json::Map<_, _>>()
                    .into();
                let mut row = json!({
                    "field": field,
                    "spec": spec.map(spec_json),
                    "states": states,
                    "color": color,
                    "state_colors": state_colors,
                    "symbol": field_symbol(spec, states),
                    "ignored": ignored,
                    "finished": finished,
                    "y": positions[field].y,
                    "height": positions[field].height,
                });
                // The zone it holds, so datum.day need not parse one (da-yw6o2),
                // that it has no off, whatever its spec row says, and that it
                // is datum's own, logged as the zone moves and never tapped,
                // so the collect widget draws no button for it (da-cyq92).
                let words = words_for(&DbAliasResolver::new(db), field, spec);
                if !words.is_empty() {
                    row["words"] = json!(words);
                }
                if field == TIMEZONE_FIELD {
                    row["zone"] = json!(latest.get(field).and_then(state_zone));
                    row["never_false"] = json!(true);
                    row["own"] = json!(true);
                }
                row
            })
            .collect(),
    ))
}

/// The symbol `field` draws where nothing more is known of an entry: its
/// spec's, else its kind's glyph (da_2phqitig), so datum.day decides none.
fn field_symbol(spec: Option<&FieldSpec>, states: &[JsonValue]) -> String {
    let kind = spec.map_or_else(|| verb_from_log(states), |s| s.verb);
    let none = PresentationSpec::default();
    let presentation = spec.map_or(&none, |s| &s.presentation);
    presentation.symbol_for(kind, None, None).to_string()
}

/// The words that log to `field` by this database's aliases, each with the
/// command it runs (da-9frv2): its own word and a word per allowed state,
/// as the line's resolver expands them, a user alias shadowing one included.
/// `<field>e` is tried too, as the name datum gave every field's end before
/// da-oklbf: it is listed only where a person's alias of that name still
/// logs to the field, so a press keeps the word they kept. A word is listed only where it expands to a
/// command on `field`, that command named as the help table names it
/// (`occur` is `moment`), so datum.day swaps a press's command for the word
/// only where the two are one line.
fn words_for(
    resolver: &impl datum_parse::alias::Resolver,
    field: &str,
    spec: Option<&datum_core::field_spec::FieldSpec>,
) -> Vec<JsonValue> {
    let states = spec
        .and_then(|s| s.allowed_states.as_deref())
        .unwrap_or_default();
    [field.to_string(), format!("{field}e")]
        .into_iter()
        .chain(states.iter().cloned())
        // A word that is a command too runs the field (da-9leah), but the
        // page answers some commands itself (`sync`, `undo`, `help`): never
        // offered as a press.
        .filter(|word| {
            datum_parse::help::find_command(word).is_none()
                && !matches!(word.as_str(), "help" | "repl")
        })
        .filter_map(|word| {
            let mut runs = resolver.any_level(&word)?.tokens;
            let (command, _) = datum_parse::help::find_command(runs.first()?)?;
            runs[0] = command.name.to_string();
            (runs.get(1).map(String::as_str) == Some(field))
                .then(|| json!({"word": word, "runs": runs}))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use datum_core::action::Action;
    use datum_core::entry::Verb;
    use datum_core::field_spec::{FieldSpec, PresentationSpec, DEFAULT_FIELD_HEIGHT};
    use datum_core::test_util::{entry_builder, fresh_db};
    use datum_core::time::chrono_compat::timestamp;
    use datum_core::time::utc_now;

    /// da-1lnf: the plain listing leads with a header, so the second
    /// column reads as the SET of states the field has been logged with.
    #[test]
    fn listing_leads_with_a_header() {
        let listing = json!([
            {"field": "work", "states": [false, true], "ignored": false},
            {"field": "x", "states": [], "ignored": false},
        ]);
        let out = format_listing(&listing, false);
        let mut lines = out.lines();
        assert_eq!(lines.next(), Some("field  states"));
        assert_eq!(lines.next(), Some("work   false true"));
        assert_eq!(lines.next(), Some("x"));
        assert_eq!(lines.next(), None);
    }

    /// da-1lnf: an ignored field is left out of the plain listing, and
    /// comes back — marked by an `ignored` column — when asked for.
    #[test]
    fn ignored_fields_are_left_out_unless_asked_for() {
        let listing = json!([
            {"field": "old", "states": [], "ignored": true},
            {"field": "work", "states": [false, true], "ignored": false},
        ]);
        let plain = format_listing(&listing, false);
        assert!(!plain.contains("old"), "ignored field leaked:\n{plain}");
        assert_eq!(
            plain.lines().collect::<Vec<_>>(),
            [
                "field  states",
                "work   false true",
                "hidden: 1 ignored (`datum fields -A` lists it)"
            ],
        );

        let all = format_listing(&listing, true);
        let mut lines = all.lines();
        assert_eq!(lines.next(), Some("field  states      ignored"));
        assert_eq!(lines.next(), Some("old                true"));
        assert_eq!(lines.next(), Some("work   false true"));
    }

    /// da-6iqxu: a finished field is hidden as an ignored one is, the footer
    /// counting each, and `-A` marks it `finished`, not `true`.
    #[test]
    fn finished_fields_are_counted_and_marked() {
        let listing = json!([
            {"field": "old", "states": [], "ignored": true},
            {"field": "sauna", "states": [], "ignored": true, "finished": true},
            {"field": "tea", "states": [], "ignored": true, "finished": true},
            {"field": "work", "states": [false, true], "ignored": false},
        ]);
        let plain = format_listing(&listing, false);
        assert_eq!(
            plain.lines().last(),
            Some("hidden: 2 finished, 1 ignored (`datum fields -A` lists them)"),
            "{plain}"
        );
        let all = format_listing(&listing, true);
        assert_eq!(
            all.lines().collect::<Vec<_>>(),
            [
                "field  states      ignored",
                "old                true",
                "sauna              finished",
                "tea                finished",
                "work   false true",
            ],
        );
    }

    /// da-dhtp: the columns are laid out with the table's own width
    /// function, so a wide-glyph field name does not push the column.
    #[test]
    fn wide_glyphs_do_not_push_the_column() {
        let listing = json!([
            {"field": "日本語", "states": ["a"], "ignored": false},
            {"field": "abcdef", "states": ["b"], "ignored": false},
        ]);
        let out = format_listing(&listing, false);
        let lines: Vec<&str> = out.lines().collect();
        // Both names are six columns wide, so both rows end at the same
        // visible column — unless the layout counted 日本語's nine BYTES.
        assert_eq!(
            crate::render::visible_width(lines[1]),
            crate::render::visible_width(lines[2]),
            "state column moved:\n{out}"
        );
    }

    #[test]
    fn lists_logged_and_declared_fields_with_their_states() {
        let db = fresh_db();
        for state in ["sad", "happy", "sad"] {
            entry_builder("mood")
                .verb(Verb::Switch)
                .state(json!(state))
                .insert(&db);
        }
        entry_builder("coffee").insert(&db);
        db.save_field_spec(&FieldSpec::new("sleep", Action::Start))
            .unwrap();

        let listing = compute_fields(&db).unwrap();
        let fields: Vec<&str> = listing
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["field"].as_str().unwrap())
            .collect();
        assert_eq!(fields, ["coffee", "mood", "sleep"]);
        assert_eq!(listing[1]["spec"], JsonValue::Null);
        assert_eq!(listing[1]["states"], json!(["happy", "sad"]));
        assert_eq!(listing[2]["spec"]["verb"], "start");
        assert_eq!(listing[2]["states"], json!([]));
    }

    /// da-vu7pi: `y` is the band's position as the pictures resolve it —
    /// the spec's where it sets one, the name's hash where it does not.
    #[test]
    fn y_is_the_pictures_own() {
        let db = fresh_db();
        entry_builder("coffee").insert(&db);
        let mut spec = FieldSpec::new("mood", Action::Switch);
        spec.presentation.y = Some(0.25);
        db.save_field_spec(&spec).unwrap();

        let listing = compute_fields(&db).unwrap();
        assert_eq!(
            listing[0]["y"],
            json!(PresentationSpec::default().resolve_position("coffee").y)
        );
        assert_eq!(listing[1]["y"], json!(0.25 - DEFAULT_FIELD_HEIGHT / 2.0));
    }

    /// da-xtkcp: `--sort frecency` puts the most used first — each use
    /// counting half as much per week of age — and a field only declared,
    /// never used, last with none.
    #[test]
    fn sort_by_frecency_counts_uses_and_halves_per_week() {
        let db = fresh_db();
        let now = utc_now();
        let used = |field: &str, days: &[i64]| {
            for (i, d) in days.iter().enumerate() {
                let at = now - chrono::Duration::days(*d) - chrono::Duration::minutes(i as i64);
                let mut e = entry_builder(field).time_start_utc(timestamp(at)).build();
                e.create_time = timestamp(at);
                db.insert_entry(&e).unwrap();
            }
        };
        used("coffee", &[0, 0, 7, 14]);
        used("mood", &[0, 0, 0]);
        db.save_field_spec(&FieldSpec::new("apple", Action::Start))
            .unwrap();

        let mut listing = compute_fields(&db).unwrap();
        by_frecency(&mut listing, &db.field_frecency(timestamp(now)).unwrap());
        let rows: Vec<(&str, f64)> = listing
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["field"].as_str().unwrap(),
                    r["frecency"].as_f64().unwrap(),
                )
            })
            .collect();
        assert_eq!(rows, [("mood", 3.0), ("coffee", 2.75), ("apple", 0.0)]);
    }

    /// da-lw7ue: `--sort recency` puts the last used first, whatever was
    /// used most, each row saying when, and a field only declared last
    /// with none.
    #[test]
    fn sort_by_recency_puts_the_last_used_first() {
        let db = fresh_db();
        // A whole millisecond: `last_used` says no finer.
        let now = chrono::DateTime::from_timestamp_millis(utc_now().timestamp_millis()).unwrap();
        let used = |field: &str, minutes: &[i64]| {
            for m in minutes {
                let at = now - chrono::Duration::minutes(*m);
                let mut e = entry_builder(field).time_start_utc(timestamp(at)).build();
                e.create_time = timestamp(at);
                db.insert_entry(&e).unwrap();
            }
        };
        used("coffee", &[90, 80, 70]);
        used("mood", &[5]);
        db.save_field_spec(&FieldSpec::new("apple", Action::Start))
            .unwrap();

        let mut listing = compute_fields(&db).unwrap();
        by_recency(&mut listing, &db.field_recency(timestamp(now)).unwrap());
        let rows: Vec<&str> = listing
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["field"].as_str().unwrap())
            .collect();
        assert_eq!(rows, ["mood", "coffee", "apple"]);
        let last = |i: usize| {
            listing[i]["last_used"]
                .as_str()
                .map(|s| s.parse::<chrono::DateTime<chrono::Utc>>().unwrap())
        };
        assert_eq!(
            last(0).map(|t| t.timestamp_millis()),
            Some((now - chrono::Duration::minutes(5)).timestamp_millis())
        );
        assert_eq!(listing[2]["last_used"], JsonValue::Null);
    }

    /// da-btyvj: an anchored field's `y` and `height` are its anchor's,
    /// scaled by the ratios — where the pictures now draw it.
    #[test]
    fn anchored_lane_is_resolved_through_its_anchor() {
        let db = fresh_db();
        let mut mood = FieldSpec::new("mood", Action::Switch);
        mood.presentation.y = Some(0.5);
        mood.presentation.height = Some(0.25);
        db.save_field_spec(&mood).unwrap();
        let mut sleep = FieldSpec::new("sleep", Action::Start);
        sleep.presentation.relative_to = Some("mood".into());
        sleep.presentation.anchor_pos_ratio = Some(-1.0);
        sleep.presentation.anchor_size_ratio = Some(0.5);
        db.save_field_spec(&sleep).unwrap();

        let listing = compute_fields(&db).unwrap();
        assert_eq!(listing[0]["height"], json!(0.25));
        assert_eq!(listing[1]["y"], json!(0.25));
        assert_eq!(listing[1]["height"], json!(0.125));
    }

    /// da-gq232: the fields named are listed alone, each row the full
    /// listing's, and a name nothing is logged or declared for gets one too,
    /// at the lane the pictures give it once it is logged.
    #[test]
    fn named_fields_are_their_rows_and_a_new_one_its_lane_to_be() {
        let db = fresh_db();
        let mut mood = FieldSpec::new("mood", Action::Switch);
        mood.presentation.y = Some(0.5);
        mood.presentation.height = Some(0.25);
        db.save_field_spec(&mood).unwrap();
        let mut sleep = FieldSpec::new("sleep", Action::Start);
        sleep.presentation.relative_to = Some("mood".into());
        sleep.presentation.anchor_pos_ratio = Some(-1.0);
        sleep.presentation.anchor_size_ratio = Some(0.5);
        db.save_field_spec(&sleep).unwrap();
        entry_builder("coffee").state(json!(2)).insert(&db);
        // Tied to a field with no spec: the resolver draws it free, both ways.
        let mut nap = FieldSpec::new("nap", Action::Start);
        nap.presentation.relative_to = Some("coffee".into());
        nap.presentation.anchor_pos_ratio = Some(1.0);
        nap.presentation.anchor_size_ratio = Some(1.0);
        db.save_field_spec(&nap).unwrap();

        let names = ["sleep", "coffee", "nap", "brandnew"].map(String::from);
        let named = compute_named_fields(&db, &names).unwrap();
        let full = compute_fields(&db).unwrap();
        let row = |listing: &JsonValue, f: &str| {
            listing
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["field"] == f)
                .cloned()
        };
        let fields: Vec<&str> = named
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["field"].as_str().unwrap())
            .collect();
        assert_eq!(fields, ["brandnew", "coffee", "nap", "sleep"]);
        for f in ["sleep", "coffee", "nap"] {
            assert_eq!(row(&named, f), row(&full, f), "{f}");
        }
        assert_eq!(row(&named, "sleep").unwrap()["y"], json!(0.25));

        let new = row(&named, "brandnew").unwrap();
        assert_eq!(row(&full, "brandnew"), None);
        assert_eq!(new["spec"], JsonValue::Null);
        assert_eq!(new["states"], json!([]));
        entry_builder("brandnew").insert(&db);
        let logged = row(&compute_fields(&db).unwrap(), "brandnew").unwrap();
        for key in ["y", "height", "color"] {
            assert_eq!(new[key], logged[key], "{key}");
        }
        assert_ne!(new["y"], json!(0.0));
    }

    /// da-yorr2: a field a template covers is listed with the template's
    /// spec and lane, in the full listing and the named one alike, as
    /// `spec <field>` and the dayview read it.
    #[test]
    fn a_template_covered_field_takes_the_templates_spec_and_lane() {
        let db = fresh_db();
        let mut issue = FieldSpec::new("issue__%hid:8%", Action::Switch);
        issue.presentation.y = Some(0.8);
        issue.presentation.height = Some(0.1);
        db.save_field_spec(&issue).unwrap();
        entry_builder("issue__abcdefgh")
            .state(json!("a"))
            .insert(&db);

        let full = compute_fields(&db).unwrap();
        let named = compute_named_fields(&db, &["issue__abcdefgh".into()]).unwrap();
        assert_eq!(full.as_array().unwrap().len(), 1, "{full}");
        let row = &full[0];
        assert_eq!(row["field"], "issue__abcdefgh");
        assert_eq!(row["y"], json!(0.8));
        assert_eq!(row["height"], json!(0.1));
        assert_ne!(row["spec"], JsonValue::Null);
        assert_eq!(named[0], *row);
    }

    /// da_2phqitig: a field with no symbol lists its kind's glyph, and a
    /// set one wins.
    #[test]
    fn a_field_lists_its_kinds_glyph_until_a_symbol_is_set() {
        let db = fresh_db();
        let kinds = [
            ("a", Action::Occur, "●"),
            ("b", Action::Start, "▬"),
            ("c", Action::Switch, "▨"),
            ("d", Action::Add, "¢"),
            ("e", Action::AllDay, "▤"),
        ];
        for (field, kind, _) in kinds {
            db.save_field_spec(&FieldSpec::new(field, kind)).unwrap();
        }
        let mut set = FieldSpec::new("f", Action::Start);
        set.presentation.symbol = Some("◆".into());
        db.save_field_spec(&set).unwrap();
        let listing = compute_fields(&db).unwrap();
        for (i, (_, _, glyph)) in kinds.iter().enumerate() {
            assert_eq!(listing[i]["symbol"], *glyph, "{}", listing[i]);
        }
        assert_eq!(listing[5]["symbol"], "◆");
    }

    #[test]
    fn colourless_field_resolves_to_md5() {
        let db = fresh_db();
        entry_builder("coffee").insert(&db);

        let listing = compute_fields(&db).unwrap();
        assert_eq!(listing[0]["field"], "coffee");
        assert_eq!(listing[0]["color"], field_hex("coffee", None));
    }

    #[test]
    fn spec_colour_wins_over_md5() {
        let db = fresh_db();
        let mut spec = FieldSpec::new("mood", Action::Switch);
        spec.color = Some("#ff6600".to_string());
        db.save_field_spec(&spec).unwrap();

        let listing = compute_fields(&db).unwrap();
        assert_eq!(listing[0]["color"], "#ff6600");
    }

    #[test]
    fn colourless_state_resolves_to_md5_of_state_not_field() {
        let db = fresh_db();
        let mut spec = FieldSpec::new("mood", Action::Switch);
        spec.color = Some("#ff6600".to_string());
        db.save_field_spec(&spec).unwrap();
        entry_builder("mood")
            .verb(Verb::Switch)
            .state(json!("happy"))
            .insert(&db);

        let listing = compute_fields(&db).unwrap();
        assert_eq!(
            listing[0]["state_colors"]["happy"],
            state_rgb("happy", None).hex(),
            "a colorless state hashes its own name, not the field's color"
        );
        assert_ne!(listing[0]["state_colors"]["happy"], listing[0]["color"]);
    }

    #[test]
    fn legacy_ansi256_number_resolves() {
        let db = fresh_db();
        let mut spec = FieldSpec::new("mood", Action::Switch);
        spec.color = Some("196".to_string());
        db.save_field_spec(&spec).unwrap();

        let listing = compute_fields(&db).unwrap();
        assert_eq!(listing[0]["color"], field_hex("mood", Some(&spec)));
    }

    #[test]
    fn allowed_states_get_resolved_colours_even_unlogged() {
        let db = fresh_db();
        let mut spec = FieldSpec::new("mood", Action::Switch);
        spec.allowed_states = Some(vec!["happy".to_string(), "sad".to_string()]);
        db.save_field_spec(&spec).unwrap();

        let listing = compute_fields(&db).unwrap();
        assert_eq!(
            listing[0]["state_colors"]["sad"],
            state_rgb("sad", None).hex()
        );
    }

    /// da-qryu8: a spec listing `true` (setup's on) gets the field's colour
    /// for it, as the CLI paints on, not the hash of the word.
    #[test]
    fn listed_true_is_painted_in_the_field_colour() {
        let db = fresh_db();
        let mut spec = FieldSpec::new("mood", Action::Switch);
        spec.allowed_states = Some(vec!["true".to_string(), "sad".to_string()]);
        db.save_field_spec(&spec).unwrap();

        let listing = compute_fields(&db).unwrap();
        assert_eq!(listing[0]["state_colors"]["true"], listing[0]["color"]);
        assert_ne!(
            listing[0]["state_colors"]["true"],
            state_rgb("true", None).hex()
        );
    }

    /// da-n2oa7: a state seen only inside a multi-state, and a number state,
    /// each get the colour the CLI paints them, keyed as the page reads them.
    #[test]
    fn multi_state_members_and_numbers_get_their_own_colours() {
        let db = fresh_db();
        let mut spec = FieldSpec::new("mood", Action::Switch);
        spec.state_colors
            .insert("bad".to_string(), "#123456".to_string());
        db.save_field_spec(&spec).unwrap();
        entry_builder("mood")
            .verb(Verb::Switch)
            .state(json!(["good", "bad"]))
            .insert(&db);
        entry_builder("level")
            .verb(Verb::Switch)
            .state(json!(3))
            .insert(&db);

        let listing = compute_fields(&db).unwrap();
        let row = |f: &str| {
            listing
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["field"] == f)
                .unwrap()
                .clone()
        };
        let (level, mood) = (row("level"), row("mood"));
        assert_eq!(
            level["state_colors"]["3"],
            state_rgb("3", None).hex(),
            "{level}"
        );
        assert_eq!(
            mood["state_colors"]["good"],
            state_rgb("good", Some(&spec)).hex(),
            "{mood}"
        );
        assert_eq!(
            mood["state_colors"]["bad"], "#123456",
            "the spec's override wins"
        );
        assert_eq!(mood["state_colors"].as_object().unwrap().len(), 2, "{mood}");
    }

    /// da-65mbu: an object state is keyed by its label, `{balatro}`, in its
    /// id's color, as the tail paints it.
    #[test]
    fn an_object_state_is_its_label_in_its_ids_colour() {
        let db = fresh_db();
        entry_builder("game")
            .verb(Verb::Switch)
            .state(json!({"id": "balatro", "medium": "videogame"}))
            .insert(&db);
        let listing = compute_fields(&db).unwrap();
        let colors = &listing[0]["state_colors"];
        assert_eq!(
            colors["{balatro}"],
            state_rgb("balatro", None).hex(),
            "{colors}"
        );
        assert_eq!(colors.as_object().unwrap().len(), 1, "{colors}");
    }
}
